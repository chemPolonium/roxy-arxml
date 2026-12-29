//! HTTP handlers. Each command takes the single project lock, changes it, and
//! returns the new snapshot so the frontend never has to guess the result.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

use super::{
    AppState, CatalogId, CompuMethodEdit, CreateRequest, CreateResponse, DataTypeEdit, DbcRequest,
    DescriptionEdit, EcuDbcRequest, EcuScopeRequest, ElementEdit, ExportEcusRequest, FibexRequest,
    FileResponse, IdRequest, ImportRequest, InspectRequest, InspectResponse, InterfaceDiffRequest,
    InterfaceEdit, MergeRequest, ObjectRequest, PlanResponse, ProjectFileResponse,
    ProjectOpenRequest, RenameRequest, RoutingGroupName, RoutingGroupRename, RuleOptionsResponse,
    RuleSection, RulesRequest, SchemaRequest, ScopeRequest, Snapshot, SwcDiffRequest,
    TypeIdsRequest, TypeNameRequest, UnitEdit, UnitMerge, UpdateRequest,
};
use crate::model::{
    CompuMethod, CompuMethodId, Diagnostic, EcuId, Phase, Project, Severity, SourceDocument, Stage,
    Unit, UnitId,
};
use crate::supplier_diff::SupplierDiff;
use crate::{append, export, import, matrix, matrix_write, mock, model, supplier_diff};

/// A user-facing failure. The message is shown directly by the frontend.
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn bad(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, self.message).into_response()
    }
}

type ApiResult<T> = Result<T, ApiError>;

pub async fn api_not_found() -> (StatusCode, &'static str) {
    (StatusCode::NOT_FOUND, "No such API route.")
}

pub async fn state(State(state): State<AppState>) -> Json<Snapshot> {
    let project = state.project.read().await;
    Json(state.snapshot(&project).await)
}

pub async fn save_project(State(state): State<AppState>) -> ApiResult<Json<ProjectFileResponse>> {
    let project = state.project.read().await;
    let content = crate::project::to_json(&project).map_err(ApiError::bad)?;
    Ok(Json(ProjectFileResponse {
        filename: crate::project::default_name(&project.name),
        content,
    }))
}

pub async fn set_schema(
    State(state): State<AppState>,
    Json(request): Json<SchemaRequest>,
) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    if project.schema != request.schema {
        let before = project.clone();
        project.schema = request.schema;
        project.touch();
        project.dirty = true;
        project.log(
            Phase::Generation,
            format!(
                "AUTOSAR schema set to {} ({}).",
                request.schema.label(),
                request.schema.file()
            ),
        );
        state.remember(before).await;
    }
    Json(state.snapshot(&project).await)
}

pub async fn open_project(
    State(state): State<AppState>,
    Json(request): Json<ProjectOpenRequest>,
) -> ApiResult<Json<Snapshot>> {
    if request.text.trim().is_empty() {
        return Err(ApiError::bad("The project file is empty."));
    }
    let mut project = crate::project::from_json(&request.text).map_err(ApiError::bad)?;
    if project.name.trim().is_empty() {
        project.name = request
            .file_name
            .trim_end_matches(".roxyproj")
            .trim()
            .to_string();
    }
    project.log(
        Phase::Import,
        format!("Opened project file {}.", request.file_name),
    );
    let mut current = state.project.write().await;
    *current = project;
    state.clear_history().await;
    Ok(Json(state.snapshot(&current).await))
}

pub async fn undo(State(state): State<AppState>) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    {
        let mut history = state.history.lock().await;
        if let Some(before) = history.past.pop() {
            history.future.push(project.clone());
            *project = before;
        }
    }
    Json(state.snapshot(&project).await)
}

pub async fn redo(State(state): State<AppState>) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    {
        let mut history = state.history.lock().await;
        if let Some(after) = history.future.pop() {
            history.past.push(project.clone());
            *project = after;
        }
    }
    Json(state.snapshot(&project).await)
}

pub async fn sample(State(state): State<AppState>) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    *project = mock::sample(None);
    model::apply_generation(&mut project);
    project.stage = Stage::Generated;
    model::sync_encoding_catalog(&mut project);
    state.remember(before).await;
    Json(state.snapshot(&project).await)
}

fn decode_uploads(files: Vec<super::UploadedFile>) -> ApiResult<Vec<(String, String)>> {
    let mut entries = Vec::with_capacity(files.len());
    for file in files {
        let bytes = BASE64
            .decode(file.data.as_bytes())
            .map_err(|_| ApiError::bad(format!("{} is not valid base64.", file.name)))?;
        let text = decode_file(&file.name, &bytes)?;
        entries.push((file.name, text));
    }
    Ok(entries)
}

fn source_documents(entries: &[(String, String)]) -> Vec<SourceDocument> {
    entries
        .iter()
        .map(|(name, text)| SourceDocument {
            name: name.clone(),
            text: std::sync::Arc::from(text.as_str()),
        })
        .collect()
}

pub async fn compare_import(
    State(state): State<AppState>,
    Json(request): Json<ImportRequest>,
) -> ApiResult<Json<SupplierDiff>> {
    if request.files.is_empty() {
        return Err(ApiError::bad("No matrix file was given."));
    }
    let entries = decode_uploads(request.files)?;
    let imported = import::parse_entries(&entries).map_err(ApiError::bad)?;
    let file = imported.files.join(", ");
    let mut incoming = Project {
        comm: imported.comm,
        ..Default::default()
    };
    model::sync_encoding_catalog(&mut incoming);
    let project = state.project.read().await;
    Ok(Json(supplier_diff::compare(
        &project,
        &incoming.comm,
        &file,
    )))
}

pub async fn merge_import(
    State(state): State<AppState>,
    Json(request): Json<MergeRequest>,
) -> ApiResult<Json<Snapshot>> {
    if request.files.is_empty() {
        return Err(ApiError::bad("No matrix file was given."));
    }
    if !request.add_all && request.rows.is_empty() {
        return Err(ApiError::bad("Select at least one changed object."));
    }
    let entries = decode_uploads(request.files)?;
    let imported = import::parse_entries(&entries).map_err(ApiError::bad)?;
    let file = imported.files.join(", ");
    let fingerprint = crate::arxml::fingerprint(
        &entries
            .iter()
            .map(|(_, text)| text.as_str())
            .collect::<String>(),
    );
    let selections: Vec<crate::supplier_merge::MergeTarget> = request
        .rows
        .into_iter()
        .map(|row| crate::supplier_merge::MergeTarget {
            kind: row.kind,
            name: row.name,
            fields: row.fields,
        })
        .collect();
    let supplier_networks: Vec<String> = imported
        .comm
        .networks
        .iter()
        .map(|network| network.name.clone())
        .collect();

    let mut project = state.project.write().await;
    let before = project.clone();
    let applied = if request.add_all {
        append::append(&mut project, &imported);
        format!("all {} new object(s)", request.added)
    } else {
        let mut incoming = Project {
            comm: imported.comm.clone(),
            ..Default::default()
        };
        model::sync_encoding_catalog(&mut incoming);
        let report = supplier_diff::compare(&project, &incoming.comm, &file);
        let mut added = vec![];
        let mut changed = vec![];
        let all_added: Vec<(String, String)> = report
            .rows
            .iter()
            .filter(|row| row.status == crate::supplier_diff::SupplierDiffStatus::Added)
            .map(|row| (row.kind.clone(), row.name.clone()))
            .collect();
        for target in &selections {
            let Some(row) = report
                .rows
                .iter()
                .find(|row| row.kind == target.kind && row.name == target.name)
            else {
                return Err(ApiError::bad(format!(
                    "{} {} is not a difference in this file.",
                    target.kind, target.name
                )));
            };
            match row.status {
                crate::supplier_diff::SupplierDiffStatus::Added => {
                    added.push((target.kind.clone(), target.name.clone()));
                }
                crate::supplier_diff::SupplierDiffStatus::Changed => {
                    if let Some(fields) = &target.fields {
                        if fields.is_empty() {
                            return Err(ApiError::bad(format!(
                                "{} {}: select at least one field.",
                                target.kind, target.name
                            )));
                        }
                        for field in fields {
                            let Some(change) = row.fields.iter().find(|item| item.label == *field)
                            else {
                                return Err(ApiError::bad(format!(
                                    "{} {} has no changed field {field}.",
                                    target.kind, target.name
                                )));
                            };
                            if !change.mergeable {
                                return Err(ApiError::bad(format!(
                                    "{} {}: field {field} cannot be merged on its own.",
                                    target.kind, target.name
                                )));
                            }
                        }
                    }
                    changed.push(target.clone());
                }
                crate::supplier_diff::SupplierDiffStatus::Conflict
                | crate::supplier_diff::SupplierDiffStatus::Missing => {
                    return Err(ApiError::bad(format!(
                        "{} {} is {:?} and cannot be applied automatically.",
                        target.kind, target.name, row.status
                    )));
                }
            }
        }
        let mut trial = project.clone();
        crate::supplier_add::apply_additions(&mut trial, &imported, &all_added, &added)
            .map_err(ApiError::bad)?;
        if !changed.is_empty() {
            crate::supplier_merge::apply_changes(&mut trial, &incoming.comm, &changed)
                .map_err(ApiError::bad)?;
        }
        *project = trial;
        format!("{} added, {} changed object(s)", added.len(), changed.len())
    };
    model::sync_encoding_catalog(&mut project);
    project.supplier_files.insert(
        0,
        crate::model::SupplierFileRecord {
            name: file,
            fingerprint,
            at: crate::stamp(),
            added: request.added,
            changed: request.changed,
            missing: request.missing,
            applied,
            networks: supplier_networks,
        },
    );
    project.supplier_files.truncate(20);
    project.touch();
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn import_matrix(
    State(state): State<AppState>,
    Json(request): Json<ImportRequest>,
) -> ApiResult<Json<Snapshot>> {
    if request.files.is_empty() {
        return Err(ApiError::bad("No matrix file was given."));
    }
    let entries = decode_uploads(request.files)?;
    let imported = import::parse_entries(&entries).map_err(ApiError::bad)?;

    let mut project = state.project.write().await;
    let before = project.clone();
    let rules = project.rules.clone();
    let files = imported.files.join(" + ");
    let counts = imported.comm.counts();
    let mut next = Project::default();
    next.name = first_stem(&entries[0].0);
    next.source_file = Some(files.clone());
    next.source_documents = source_documents(&entries);
    next.mock = false;
    next.comm = imported.comm;
    next.provenance = imported.provenance;
    next.diagnostics = imported.diagnostics;
    next.rules = rules;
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
    *project = next;
    model::sync_encoding_catalog(&mut project);
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn append_matrix(
    State(state): State<AppState>,
    Json(request): Json<ImportRequest>,
) -> ApiResult<Json<Snapshot>> {
    if request.files.is_empty() {
        return Err(ApiError::bad("No ARXML file was given."));
    }
    let new_entries = decode_uploads(request.files)?;
    let new_names: Vec<String> = new_entries.iter().map(|(name, _)| name.clone()).collect();

    let mut project = state.project.write().await;
    if project.comm.signals.is_empty() {
        return Err(ApiError::bad(
            "Import a matrix first; there is nothing to append these files to.",
        ));
    }
    let mut entries: Vec<(String, String)> = project
        .source_documents
        .iter()
        .map(|document| (document.name.clone(), document.text.to_string()))
        .collect();
    if entries.is_empty() && !project.source_paths.is_empty() {
        for path in &project.source_paths {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let text = std::fs::read_to_string(path).map_err(|error| {
                ApiError::bad(format!(
                    "The project was opened from {name}, which can no longer be read: {error}."
                ))
            })?;
            entries.push((name, text));
        }
    }
    if entries.is_empty() {
        return Err(ApiError::bad(
            "This project does not keep its ARXML sources; import all files together instead.",
        ));
    }
    entries.extend(new_entries.iter().cloned());
    let imported = import::parse_entries(&entries).map_err(ApiError::bad)?;
    if imported.format == crate::arxml::SourceFormat::Dbc {
        return Err(ApiError::bad(
            "A DBC is one self-contained matrix and cannot be appended; import ARXML extracts.",
        ));
    }

    let before = project.clone();
    let had_documents = !project.source_documents.is_empty();
    let report = append::append(&mut project, &imported);
    let files = imported.files.join(" + ");
    project.source_file = Some(files.clone());
    if had_documents {
        project
            .source_documents
            .extend(source_documents(&new_entries));
    } else {
        project.source_documents = source_documents(&entries);
    }
    project.source_paths.clear();
    project.source_stamps.clear();
    project.diagnostics = imported.diagnostics;
    project.diagnostics.push(Diagnostic::new(
        Severity::Info,
        "RXA-1001",
        format!(
            "{} Appended files: {}. The existing objects and hand edits were kept.",
            report.headline(),
            new_names.join(" + ")
        ),
        Phase::Import,
    ));
    project.log(
        Phase::Import,
        format!(
            "{} Appended files: {}.",
            report.headline(),
            new_names.join(" + ")
        ),
    );
    model::sync_encoding_catalog(&mut project);
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn generate(State(state): State<AppState>) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    model::apply_generation(&mut project);
    model::sync_encoding_catalog(&mut project);
    state.remember(before).await;
    Json(state.snapshot(&project).await)
}

/// Confirm guessed data types, then regenerate so the report and the type
/// statuses on screen match the decision.
pub async fn confirm_types(
    State(state): State<AppState>,
    Json(request): Json<TypeIdsRequest>,
) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let ids = if request.ids.is_empty() {
        model::reviewable_types(&project)
            .into_iter()
            .map(|(id, _, _)| id)
            .collect()
    } else {
        request.ids
    };
    let names = model::confirm_data_types(&mut project, &ids);
    if !names.is_empty() {
        project.log(
            Phase::Generation,
            format!("Confirmed data types: {}", names.join(", ")),
        );
        model::apply_generation(&mut project);
        model::sync_encoding_catalog(&mut project);
        state.remember(before).await;
    }
    Json(state.snapshot(&project).await)
}

pub async fn clear_type(
    State(state): State<AppState>,
    Json(request): Json<TypeNameRequest>,
) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    if model::clear_type_confirmation(&mut project, &request.name) {
        project.log(
            Phase::Generation,
            format!("{} is flagged for review again.", request.name),
        );
        model::apply_generation(&mut project);
        model::sync_encoding_catalog(&mut project);
        state.remember(before).await;
    }
    Json(state.snapshot(&project).await)
}

pub async fn validate(State(state): State<AppState>) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    model::validate(&mut project);
    if project.counts().elements > 0 {
        project.stage = Stage::Validated;
    }
    state.remember(before).await;
    Json(state.snapshot(&project).await)
}

pub async fn update_rules(
    State(state): State<AppState>,
    Json(request): Json<RulesRequest>,
) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    project.rules = request.rules;
    project.touch();
    project.dirty = true;
    project.log(Phase::Generation, "Mapping rules changed.");
    state.remember(before).await;
    Json(state.snapshot(&project).await)
}

pub async fn rule_options(State(state): State<AppState>) -> Json<RuleOptionsResponse> {
    let project = state.project.read().await;
    let sections = model::rule_options(&project)
        .into_iter()
        .map(|(title, options)| RuleSection { title, options })
        .collect();
    Json(RuleOptionsResponse {
        sections,
        example: model::rule_preview_example(&project),
    })
}

pub async fn inspect(
    State(state): State<AppState>,
    Json(request): Json<InspectRequest>,
) -> Json<InspectResponse> {
    let project = state.project.read().await;
    let key = model::Key::new(request.kind, request.id);
    Json(InspectResponse {
        description: project.describe(key).unwrap_or_default(),
        groups: model::properties(&project, key),
        notes: model::notes_for(&project, key),
    })
}

pub async fn export_plan(State(state): State<AppState>) -> Json<PlanResponse> {
    let project = state.project.read().await;
    let plan = model::plan_export(&project);
    let summary = format!(
        "{} 个接口 · {} 个数据元素 · {} 个数据类型 · {} 个数据类型映射 · 排除 {} · 阻断 {}",
        plan.interfaces.len(),
        plan.elements.len(),
        plan.types.len(),
        plan.mappings,
        plan.excluded.len(),
        plan.blockers
            .iter()
            .filter(|line| line.severity == Severity::Error)
            .count()
    );
    let baseline = project
        .mapping_baseline
        .as_ref()
        .map(|baseline| baseline.diff(&project));
    Json(PlanResponse {
        plan,
        summary,
        baseline,
    })
}

pub async fn set_baseline(State(state): State<AppState>) -> Json<crate::model::BaselineDiff> {
    let mut project = state.project.write().await;
    let before = project.clone();
    project.mapping_baseline = Some(model::capture_baseline(&project));
    project.touch();
    let diff = project
        .mapping_baseline
        .as_ref()
        .map(|baseline| baseline.diff(&project))
        .unwrap_or_else(|| crate::model::capture_baseline(&project).diff(&project));
    state.remember(before).await;
    Json(diff)
}

pub async fn network_load(State(state): State<AppState>) -> Json<crate::model::TrafficReport> {
    let project = state.project.read().await;
    Json(crate::model::plan_traffic(&project))
}

pub async fn traceability(State(state): State<AppState>) -> Json<Vec<crate::model::TraceRow>> {
    let project = state.project.read().await;
    Json(crate::model::traceability(&project))
}

pub async fn compare_interfaces(
    State(state): State<AppState>,
    Json(request): Json<InterfaceDiffRequest>,
) -> ApiResult<Json<crate::arxml::interface_diff::InterfaceDiff>> {
    let project = state.project.read().await;
    crate::arxml::interface_diff::compare(&request.text, &project, &request.file_name)
        .map(Json)
        .map_err(ApiError::bad)
}

pub async fn compare_swc(
    State(state): State<AppState>,
    Json(request): Json<SwcDiffRequest>,
) -> ApiResult<Json<crate::arxml::swc_diff::SwcDiff>> {
    let project = state.project.read().await;
    crate::arxml::swc_diff::compare(&request.text, &project, &request.file_name)
        .map(Json)
        .map_err(ApiError::bad)
}

pub async fn export(State(state): State<AppState>) -> Json<FileResponse<export::ExportReport>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let plan = model::plan_export(&project);
    let (content, mut report) = export::arxml(&project, &plan);
    let filename = export::default_name(&project.name);
    if !content.is_empty() {
        report.path = Some(filename.clone());
        project.last_export = Some(filename.clone());
        project.mapping_baseline = Some(model::capture_baseline(&project));
        project.stage = Stage::Exported;
        project.touch();
    }
    project.export_report = Some(report.clone());
    state.remember(before).await;
    Json(FileResponse {
        filename,
        content,
        report,
    })
}

pub async fn export_dbc(
    State(state): State<AppState>,
    Json(request): Json<DbcRequest>,
) -> Json<FileResponse<crate::dbc_export::DbcReport>> {
    let project = state.project.read().await;
    let (content, report) =
        crate::dbc_export::dbc(&project, request.network.map(crate::model::NetworkId));
    let network = if report.network.is_empty() {
        "CAN"
    } else {
        report.network.as_str()
    };
    Json(FileResponse {
        filename: crate::dbc_export::default_name(&project.name, network),
        content,
        report,
    })
}

pub async fn export_fibex(
    State(state): State<AppState>,
    Json(request): Json<FibexRequest>,
) -> Json<FileResponse<crate::fibex_export::FibexReport>> {
    let project = state.project.read().await;
    let (content, report) =
        crate::fibex_export::fibex(&project, request.network.map(crate::model::NetworkId));
    let network = if report.network.is_empty() {
        "FlexRay"
    } else {
        report.network.as_str()
    };
    Json(FileResponse {
        filename: crate::fibex_export::default_name(&project.name, network),
        content,
        report,
    })
}

pub async fn save_matrix(
    State(state): State<AppState>,
) -> Json<FileResponse<matrix_write::MatrixReport>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let (content, mut report) = matrix_write::arxml(&project);
    let filename = matrix_write::default_name(&project.name);
    if !content.is_empty() {
        report.path = Some(filename.clone());
        project.touch();
    }
    project.matrix_report = Some(report.clone());
    state.remember(before).await;
    Json(FileResponse {
        filename,
        content,
        report,
    })
}

pub async fn save_matrix_scope(
    State(state): State<AppState>,
    Json(request): Json<ScopeRequest>,
) -> ApiResult<Json<FileResponse<matrix_write::MatrixReport>>> {
    if request.networks.is_empty() {
        return Err(ApiError::bad("Choose at least one network."));
    }
    let mut project = state.project.write().await;
    let mut networks = vec![];
    for id in request.networks {
        let network = crate::model::NetworkId(id);
        if project.comm.network(network).is_none() {
            return Err(ApiError::bad(format!(
                "Network #{id} is not in the matrix."
            )));
        }
        networks.push(network);
    }
    let before = project.clone();
    let scoped = crate::scope::for_networks(&project, &networks);
    let filename = matrix_write::default_name(&format!("{}_Scoped", scoped.name));
    let (content, mut report) = matrix_write::arxml(&scoped);
    if !content.is_empty() {
        report.path = Some(filename.clone());
        project.touch();
    }
    project.matrix_report = Some(report.clone());
    state.remember(before).await;
    Ok(Json(FileResponse {
        filename,
        content,
        report,
    }))
}

pub async fn export_dbc_ecu(
    State(state): State<AppState>,
    Json(request): Json<EcuDbcRequest>,
) -> ApiResult<Json<FileResponse<crate::dbc_export::DbcReport>>> {
    let project = state.project.read().await;
    let ecu = EcuId(request.ecu);
    if project.comm.ecu(ecu).is_none() {
        return Err(ApiError::bad(format!(
            "ECU #{} is not in the matrix.",
            request.ecu
        )));
    }
    let scoped = crate::scope::for_ecu(&project, ecu);
    let requested = request.network.map(crate::model::NetworkId);
    let network = requested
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
        .ok_or_else(|| ApiError::bad("The ECU has no CAN/CAN FD network to export."))?;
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
            project
                .comm
                .ecu(ecu)
                .map(|ecu| ecu.name.as_str())
                .unwrap_or("ECU")
        ),
        &name,
    );
    Ok(Json(FileResponse {
        filename,
        content,
        report,
    }))
}

pub async fn save_matrix_ecu(
    State(state): State<AppState>,
    Json(request): Json<EcuScopeRequest>,
) -> ApiResult<Json<FileResponse<matrix_write::MatrixReport>>> {
    let mut project = state.project.write().await;
    let ecu = EcuId(request.ecu);
    if project.comm.ecu(ecu).is_none() {
        return Err(ApiError::bad(format!(
            "ECU #{} is not in the matrix.",
            request.ecu
        )));
    }
    let before = project.clone();
    let scoped = crate::scope::for_ecu(&project, ecu);
    let ecu_name = project
        .comm
        .ecu(ecu)
        .map(|ecu| ecu.name.clone())
        .unwrap_or_default();
    let filename = matrix_write::default_name(&format!("{}_{}_Extract", scoped.name, ecu_name));
    let (content, mut report) = matrix_write::arxml(&scoped);
    if !content.is_empty() {
        report.path = Some(filename.clone());
        project.touch();
    }
    project.matrix_report = Some(report.clone());
    state.remember(before).await;
    Ok(Json(FileResponse {
        filename,
        content,
        report,
    }))
}

pub async fn export_ecus(
    State(state): State<AppState>,
    Json(request): Json<ExportEcusRequest>,
) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    project.export_ecus = request.ecus.into_iter().map(EcuId).collect();
    project.touch();
    state.remember(before).await;
    Json(state.snapshot(&project).await)
}

pub async fn rename_object(
    State(state): State<AppState>,
    Json(request): Json<RenameRequest>,
) -> ApiResult<Json<Snapshot>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let key = model::Key::new(request.kind, request.id);
    if !matrix::rename(&mut project, key, &request.name) {
        return Err(ApiError::bad(
            "That name is empty or already used by another object of the same kind.",
        ));
    }
    model::sync_encoding_catalog(&mut project);
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn create_object(
    State(state): State<AppState>,
    Json(request): Json<CreateRequest>,
) -> ApiResult<Json<CreateResponse>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let id = matrix::create(&mut project, request.kind, &request.edit).map_err(ApiError::bad)?;
    model::sync_encoding_catalog(&mut project);
    state.remember(before).await;
    Ok(Json(CreateResponse {
        project: state.snapshot(&project).await,
        id,
    }))
}

pub async fn update_object(
    State(state): State<AppState>,
    Json(request): Json<UpdateRequest>,
) -> ApiResult<Json<Snapshot>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let key = model::Key::new(request.kind, request.id);
    matrix::apply_edit(&mut project, key, &request.edit).map_err(ApiError::bad)?;
    model::sync_encoding_catalog(&mut project);
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn save_socket(
    State(state): State<AppState>,
    Json(edit): Json<matrix::SoAdSocketEdit>,
) -> ApiResult<Json<CreateResponse>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let id = matrix::save_socket(&mut project, &edit).map_err(ApiError::bad)?;
    state.remember(before).await;
    Ok(Json(CreateResponse {
        project: state.snapshot(&project).await,
        id,
    }))
}

pub async fn delete_socket(
    State(state): State<AppState>,
    Json(request): Json<IdRequest>,
) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    matrix::delete_socket(&mut project, request.id);
    state.remember(before).await;
    Json(state.snapshot(&project).await)
}

pub async fn save_bundle(
    State(state): State<AppState>,
    Json(edit): Json<matrix::SoAdBundleEdit>,
) -> ApiResult<Json<CreateResponse>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let id = matrix::save_bundle(&mut project, &edit).map_err(ApiError::bad)?;
    state.remember(before).await;
    Ok(Json(CreateResponse {
        project: state.snapshot(&project).await,
        id,
    }))
}

pub async fn delete_bundle(
    State(state): State<AppState>,
    Json(request): Json<IdRequest>,
) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    matrix::delete_bundle(&mut project, request.id);
    state.remember(before).await;
    Json(state.snapshot(&project).await)
}

pub async fn rename_routing_group(
    State(state): State<AppState>,
    Json(request): Json<RoutingGroupRename>,
) -> ApiResult<Json<Snapshot>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    matrix::rename_routing_group(&mut project, &request.from, &request.to)
        .map_err(ApiError::bad)?;
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn delete_routing_group(
    State(state): State<AppState>,
    Json(request): Json<RoutingGroupName>,
) -> ApiResult<Json<Snapshot>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    matrix::delete_routing_group(&mut project, &request.name).map_err(ApiError::bad)?;
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn save_gateway(
    State(state): State<AppState>,
    Json(edit): Json<matrix::GatewayEdit>,
) -> ApiResult<Json<CreateResponse>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let id = matrix::save_gateway(&mut project, &edit).map_err(ApiError::bad)?;
    state.remember(before).await;
    Ok(Json(CreateResponse {
        project: state.snapshot(&project).await,
        id,
    }))
}

pub async fn delete_gateway(
    State(state): State<AppState>,
    Json(request): Json<IdRequest>,
) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    matrix::delete_gateway(&mut project, request.id);
    state.remember(before).await;
    Json(state.snapshot(&project).await)
}

pub async fn save_service(
    State(state): State<AppState>,
    Json(edit): Json<matrix::SomeIpServiceEdit>,
) -> ApiResult<Json<CreateResponse>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let id = matrix::save_service(&mut project, &edit).map_err(ApiError::bad)?;
    state.remember(before).await;
    Ok(Json(CreateResponse {
        project: state.snapshot(&project).await,
        id,
    }))
}

pub async fn delete_service(
    State(state): State<AppState>,
    Json(request): Json<IdRequest>,
) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    matrix::delete_service(&mut project, request.id);
    state.remember(before).await;
    Json(state.snapshot(&project).await)
}

pub async fn update_element(
    State(state): State<AppState>,
    Json(request): Json<ElementEdit>,
) -> ApiResult<Json<Snapshot>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    model::edit_element(
        &mut project,
        request.id,
        request.name.as_deref(),
        request.data_type,
        request.interface,
        request.comment.as_deref(),
    )
    .map_err(ApiError::bad)?;
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn update_description(
    State(state): State<AppState>,
    Json(request): Json<DescriptionEdit>,
) -> ApiResult<Json<Snapshot>> {
    let key = model::Key::new(request.kind, request.id);
    let mut project = state.project.write().await;
    if request.kind == model::Kind::Rule || project.describe(key).is_none() {
        return Err(ApiError::bad("That object is no longer in the model."));
    }
    let before = project.clone();
    let text = request.text.trim().to_string();
    let text = (!text.is_empty()).then_some(text);
    match key.kind {
        model::Kind::Interface => {
            if let Some(interface) = project
                .model
                .interfaces
                .iter_mut()
                .find(|item| item.id.get() == key.id)
            {
                interface.comment = text;
                interface.edited = true;
            }
        }
        model::Kind::DataType => {
            if let Some(data_type) = project
                .model
                .types
                .iter_mut()
                .find(|item| item.id.get() == key.id)
            {
                data_type.comment = text;
                data_type.edited = true;
            }
        }
        model::Kind::DataElement => {
            if let Some(element) = project
                .model
                .elements
                .iter_mut()
                .find(|item| item.id.get() == key.id)
            {
                element.comment = text;
                element.status = model::GenStatus::Modified;
            }
        }
        _ => project.comm.set_description(key, text.as_deref()),
    }
    project.dirty = true;
    project.touch();
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn update_interface(
    State(state): State<AppState>,
    Json(request): Json<InterfaceEdit>,
) -> ApiResult<Json<Snapshot>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    model::edit_interface(&mut project, request.id, &request.name).map_err(ApiError::bad)?;
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn update_data_type(
    State(state): State<AppState>,
    Json(request): Json<DataTypeEdit>,
) -> ApiResult<Json<Snapshot>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    model::edit_data_type(
        &mut project,
        request.id,
        &request.name,
        &request.base_type,
        request.unit.as_deref(),
        request.factor,
        request.offset,
    )
    .map_err(ApiError::bad)?;
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn save_unit(
    State(state): State<AppState>,
    Json(request): Json<UnitEdit>,
) -> ApiResult<Json<Snapshot>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let short = request.short_name.trim().to_string();
    let display = request.display_name.trim().to_string();
    if short.is_empty() || display.is_empty() {
        return Err(ApiError::bad(
            "A unit needs a short name and a display name.",
        ));
    }
    if !crate::export::identifier_ok(&short) {
        return Err(ApiError::bad(
            "A unit short name must start with a letter and use only letters and digits.",
        ));
    }
    if project.comm.units.iter().any(|unit| {
        Some(unit.id.get()) != request.id && unit.short_name.eq_ignore_ascii_case(&short)
    }) {
        return Err(ApiError::bad(format!(
            "Unit short name {short} is already used."
        )));
    }
    let id = request.id.map(UnitId).unwrap_or_else(|| {
        UnitId(
            project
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
        long_name: request.long_name.trim().to_string(),
        display_name: display.clone(),
        factor_si_to_unit: request.factor_si_to_unit,
        offset_si_to_unit: request.offset_si_to_unit,
    };
    match project.comm.units.iter_mut().find(|item| item.id == id) {
        Some(item) => *item = unit,
        None => project.comm.units.push(unit),
    }
    let methods: Vec<CompuMethodId> = project
        .comm
        .compu_methods
        .iter()
        .filter(|method| method.unit == Some(id))
        .map(|method| method.id)
        .collect();
    for signal in &mut project.comm.signals {
        if signal
            .compu_method
            .is_some_and(|method| methods.contains(&method))
        {
            signal.unit = Some(display.clone());
        }
    }
    for data_type in &mut project.model.types {
        if data_type
            .compu_method
            .is_some_and(|method| methods.contains(&method))
        {
            data_type.unit = Some(display.clone());
        }
    }
    model::sync_encoding_catalog(&mut project);
    if !project.model.elements.is_empty() {
        model::apply_generation(&mut project);
        model::sync_encoding_catalog(&mut project);
    }
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn save_compu_method(
    State(state): State<AppState>,
    Json(request): Json<CompuMethodEdit>,
) -> ApiResult<Json<Snapshot>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let name = request.name.trim().to_string();
    if name.is_empty() {
        return Err(ApiError::bad("A computation method needs a name."));
    }
    if !crate::export::identifier_ok(&name) {
        return Err(ApiError::bad(
            "A computation method name must start with a letter and use only letters and digits.",
        ));
    }
    if project.comm.compu_methods.iter().any(|method| {
        Some(method.id.get()) != request.id && method.name.eq_ignore_ascii_case(&name)
    }) {
        return Err(ApiError::bad(format!(
            "Computation method {name} is already used."
        )));
    }
    if let Some(unit) = request.unit
        && project.comm.units.iter().all(|item| item.id != unit)
    {
        return Err(ApiError::bad("That unit is not in the catalog."));
    }
    let mut factor = request.factor;
    let mut offset = request.offset;
    let mut values = request.values.clone();
    match request.category {
        crate::model::CompuMethodCategory::Linear => values.clear(),
        crate::model::CompuMethodCategory::TextTable => {
            if values.is_empty() {
                return Err(ApiError::bad(
                    "A text table computation method needs at least one value.",
                ));
            }
            factor = 1.0;
            offset = 0.0;
        }
        crate::model::CompuMethodCategory::ScaleLinearAndTextTable => {
            if values.is_empty() {
                return Err(ApiError::bad(
                    "A linear + text table computation method needs at least one text value.",
                ));
            }
            if factor == 0.0 {
                return Err(ApiError::bad(
                    "A linear + text table computation method cannot have factor 0.",
                ));
            }
        }
    }
    let id = request.id.map(CompuMethodId).unwrap_or_else(|| {
        CompuMethodId(
            project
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
        category: request.category,
        unit: request.unit.map(UnitId),
        factor,
        offset,
        values: values.clone(),
    };
    match project
        .comm
        .compu_methods
        .iter_mut()
        .find(|item| item.id == id)
    {
        Some(item) => *item = method,
        None => project.comm.compu_methods.push(method),
    }
    let unit = request
        .unit
        .and_then(|unit| {
            project
                .comm
                .units
                .iter()
                .find(|item| item.id == UnitId(unit))
        })
        .map(|unit| unit.display_name.clone());
    for signal in &mut project.comm.signals {
        if signal.compu_method == Some(id) {
            signal.factor = factor;
            signal.offset = offset;
            signal.values = values.clone();
            signal.unit = unit.clone();
        }
    }
    for data_type in &mut project.model.types {
        if data_type.compu_method == Some(id) {
            data_type.factor = (factor != 1.0).then_some(factor);
            data_type.offset = (offset != 0.0).then_some(offset);
            data_type.values = values.clone();
            data_type.unit = unit.clone();
        }
    }
    model::apply_generation(&mut project);
    model::sync_encoding_catalog(&mut project);
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn merge_units(
    State(state): State<AppState>,
    Json(request): Json<UnitMerge>,
) -> ApiResult<Json<Snapshot>> {
    let mut project = state.project.write().await;
    let before = project.clone();
    model::merge_units(&mut project, UnitId(request.source), UnitId(request.target))
        .map_err(ApiError::bad)?;
    model::sync_encoding_catalog(&mut project);
    if !project.model.elements.is_empty() {
        model::apply_generation(&mut project);
        model::sync_encoding_catalog(&mut project);
    }
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn delete_unit(
    State(state): State<AppState>,
    Json(request): Json<CatalogId>,
) -> ApiResult<Json<Snapshot>> {
    let mut project = state.project.write().await;
    if project
        .comm
        .compu_methods
        .iter()
        .any(|method| method.unit == Some(UnitId(request.id)))
    {
        return Err(ApiError::bad(
            "That unit is used by a computation method; detach it first.",
        ));
    }
    let before = project.clone();
    project
        .comm
        .units
        .retain(|unit| unit.id.get() != request.id);
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn delete_compu_method(
    State(state): State<AppState>,
    Json(request): Json<CatalogId>,
) -> ApiResult<Json<Snapshot>> {
    let mut project = state.project.write().await;
    if project
        .comm
        .signals
        .iter()
        .any(|signal| signal.compu_method == Some(CompuMethodId(request.id)))
        || project
            .model
            .types
            .iter()
            .any(|data_type| data_type.compu_method == Some(CompuMethodId(request.id)))
    {
        return Err(ApiError::bad(
            "That computation method is still used by a signal or data type.",
        ));
    }
    let before = project.clone();
    project
        .comm
        .compu_methods
        .retain(|method| method.id != request.id);
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn delete_object(
    State(state): State<AppState>,
    Json(request): Json<ObjectRequest>,
) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    let key = model::Key::new(request.kind, request.id);
    matrix::delete(&mut project, key);
    project
        .comm
        .descriptions
        .retain(|description| description.object != key);
    model::sync_encoding_catalog(&mut project);
    state.remember(before).await;
    Json(state.snapshot(&project).await)
}

fn decode_file(name: &str, bytes: &[u8]) -> ApiResult<String> {
    if import::is_dbc_path(std::path::Path::new(name)) {
        crate::dbc_import::decode(bytes, name)
            .map(|(text, _)| text.into_owned())
            .map_err(ApiError::bad)
    } else {
        String::from_utf8(bytes.to_vec())
            .map_err(|_| ApiError::bad(format!("{name} is not UTF-8 ARXML.")))
    }
}

fn first_stem(name: &str) -> String {
    std::path::Path::new(name)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Project".into())
}
