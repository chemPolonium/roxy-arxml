//! HTTP API and static-file host for the web UI.
//!
//! The Rust side owns the matrix, the generator and the writers. The frontend
//! fetches a `Snapshot`, sends commands, and renders the result; it never parses
//! or writes ARXML itself.

use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use tokio::sync::{Mutex, RwLock};
use tower_http::trace::TraceLayer;

use crate::model::Project;

mod dto;
mod handlers;
#[cfg(test)]
mod tests;

pub use dto::*;

/// The single-user application state. A local Roxy instance serves one project;
/// commands are serialized by the async `RwLock`.
#[derive(Clone)]
pub struct AppState {
    project: Arc<RwLock<Project>>,
    history: Arc<Mutex<History>>,
}

/// Before/after snapshots for the workbench. A local single-user session keeps
/// a bounded history; a new edit clears the redo branch.
#[derive(Default)]
struct History {
    past: Vec<Project>,
    future: Vec<Project>,
}

const HISTORY_LIMIT: usize = 50;

impl AppState {
    pub fn new() -> Self {
        Self {
            project: Arc::new(RwLock::new(Project::default())),
            history: Arc::new(Mutex::new(History::default())),
        }
    }

    /// Record the state before a successful edit. Failed edits never reach this.
    async fn remember(&self, before: Project) {
        let mut history = self.history.lock().await;
        history.past.push(before);
        if history.past.len() > HISTORY_LIMIT {
            history.past.remove(0);
        }
        history.future.clear();
    }

    async fn history_flags(&self) -> (bool, bool) {
        let history = self.history.lock().await;
        (!history.past.is_empty(), !history.future.is_empty())
    }

    /// Opening another project replaces the whole model, so the old undo/redo
    /// history no longer describes anything the workbench can go back to.
    async fn clear_history(&self) {
        let mut history = self.history.lock().await;
        history.past.clear();
        history.future.clear();
    }

    async fn snapshot(&self, project: &Project) -> Snapshot {
        let (can_undo, can_redo) = self.history_flags().await;
        let mut snapshot = Snapshot::of(project);
        snapshot.can_undo = can_undo;
        snapshot.can_redo = can_redo;
        snapshot
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/state", get(handlers::state))
        .route("/undo", post(handlers::undo))
        .route("/redo", post(handlers::redo))
        .route("/project/save", post(handlers::save_project))
        .route("/project/open", post(handlers::open_project))
        .route("/schema", post(handlers::set_schema))
        .route("/sample", post(handlers::sample))
        .route("/import", post(handlers::import_matrix))
        .route("/import/add", post(handlers::append_matrix))
        .route("/import/compare", post(handlers::compare_import))
        .route("/import/merge", post(handlers::merge_import))
        .route("/generate", post(handlers::generate))
        .route("/validate", post(handlers::validate))
        .route("/types/confirm", post(handlers::confirm_types))
        .route("/types/clear", post(handlers::clear_type))
        .route("/rules", post(handlers::update_rules))
        .route("/rules/options", get(handlers::rule_options))
        .route("/inspect", post(handlers::inspect))
        .route("/export-plan", get(handlers::export_plan))
        .route("/baseline", post(handlers::set_baseline))
        .route("/network-load", get(handlers::network_load))
        .route("/traceability", get(handlers::traceability))
        .route("/interfaces/compare", post(handlers::compare_interfaces))
        .route("/swc/compare", post(handlers::compare_swc))
        .route("/export", post(handlers::export))
        .route("/export-dbc", post(handlers::export_dbc))
        .route("/export-fibex", post(handlers::export_fibex))
        .route("/matrix/save", post(handlers::save_matrix))
        .route("/matrix/save-scope", post(handlers::save_matrix_scope))
        .route("/matrix/save-ecu", post(handlers::save_matrix_ecu))
        .route("/export-dbc-ecu", post(handlers::export_dbc_ecu))
        .route("/export-ecus", post(handlers::export_ecus))
        .route("/matrix/rename", post(handlers::rename_object))
        .route("/matrix/delete", post(handlers::delete_object))
        .route("/matrix/create", post(handlers::create_object))
        .route("/matrix/update", post(handlers::update_object))
        .route("/soad/socket", post(handlers::save_socket))
        .route("/soad/socket/delete", post(handlers::delete_socket))
        .route("/soad/bundle", post(handlers::save_bundle))
        .route("/soad/bundle/delete", post(handlers::delete_bundle))
        .route("/gateway", post(handlers::save_gateway))
        .route("/gateway/delete", post(handlers::delete_gateway))
        .route("/someip/service", post(handlers::save_service))
        .route("/someip/service/delete", post(handlers::delete_service))
        .route(
            "/soad/routing-group/rename",
            post(handlers::rename_routing_group),
        )
        .route(
            "/soad/routing-group/delete",
            post(handlers::delete_routing_group),
        )
        .route("/element/update", post(handlers::update_element))
        .route("/interface/update", post(handlers::update_interface))
        .route("/data-type/update", post(handlers::update_data_type))
        .route("/description", post(handlers::update_description))
        .route("/units", post(handlers::save_unit))
        .route("/units/merge", post(handlers::merge_units))
        .route("/units/delete", post(handlers::delete_unit))
        .route("/compu-methods", post(handlers::save_compu_method))
        .route("/compu-methods/delete", post(handlers::delete_compu_method))
        .fallback(handlers::api_not_found)
        .with_state(state);

    Router::new()
        .nest("/api", api)
        // Matrices arrive as base64 inside JSON; the 2 MiB extractor default
        // rejects a single large ARXML or a multi-file append.
        .layer(DefaultBodyLimit::max(128 * 1024 * 1024))
        .layer(TraceLayer::new_for_http())
}

/// A loopback URL even when the address is bound to every interface.
/// Kept with the test-only API harness for its historical URL contract test.
fn browser_url(address: std::net::SocketAddr) -> String {
    let host = if address.ip().is_unspecified() {
        "127.0.0.1".to_string()
    } else {
        address.ip().to_string()
    };
    let host = if host.contains(':') {
        format!("[{host}]")
    } else {
        host
    };
    format!("http://{host}:{}/", address.port())
}
