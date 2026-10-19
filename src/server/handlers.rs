//! HTTP handlers. Each command takes the single project lock, changes it, and
//! returns the new snapshot so the frontend never has to guess the result.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

use super::{
    AppState, CreateRequest, CreateResponse, ExportEcusRequest, FileResponse, ImportRequest,
    InspectRequest, InspectResponse, ObjectRequest, PlanResponse, RenameRequest,
    RuleOptionsResponse, RuleSection, RulesRequest, Snapshot, TypeIdsRequest, TypeNameRequest,
    UpdateRequest,
};
use crate::model::{Diagnostic, Phase, Project, Severity, Stage};
use crate::{export, import, matrix, matrix_write, mock, model};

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
    project.stage = Stage::Imported;
    state.remember(before).await;
    Json(state.snapshot(&project).await)
}

pub async fn import_matrix(
    State(state): State<AppState>,
    Json(request): Json<ImportRequest>,
) -> ApiResult<Json<Snapshot>> {
    if request.files.is_empty() {
        return Err(ApiError::bad("No matrix file was given."));
    }
    let mut entries = Vec::with_capacity(request.files.len());
    for file in request.files {
        let bytes = BASE64
            .decode(file.data.as_bytes())
            .map_err(|_| ApiError::bad(format!("{} is not valid base64.", file.name)))?;
        let text = decode_file(&file.name, &bytes)?;
        entries.push((file.name, text));
    }
    let imported = import::parse_entries(&entries).map_err(ApiError::bad)?;

    let mut project = state.project.write().await;
    let before = project.clone();
    let rules = project.rules.clone();
    let files = imported.files.join(" + ");
    let counts = imported.comm.counts();
    let mut next = Project::default();
    next.name = first_stem(&entries[0].0);
    next.source_file = Some(files.clone());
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
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn generate(State(state): State<AppState>) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    model::apply_generation(&mut project);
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
        "{} interfaces · {} data elements · {} data types · {} excluded · {} blocking",
        plan.interfaces.len(),
        plan.elements.len(),
        plan.types.len(),
        plan.excluded.len(),
        plan.blockers
            .iter()
            .filter(|line| line.severity == Severity::Error)
            .count()
    );
    Json(PlanResponse { plan, summary })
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

pub async fn export_ecus(
    State(state): State<AppState>,
    Json(request): Json<ExportEcusRequest>,
) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    project.export_ecus = request.ecus;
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
    state.remember(before).await;
    Ok(Json(state.snapshot(&project).await))
}

pub async fn delete_object(
    State(state): State<AppState>,
    Json(request): Json<ObjectRequest>,
) -> Json<Snapshot> {
    let mut project = state.project.write().await;
    let before = project.clone();
    matrix::delete(&mut project, model::Key::new(request.kind, request.id));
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
