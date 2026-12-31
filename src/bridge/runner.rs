//! MATLAB process runner for the optional Simulink Bridge.
//!
//! The runner writes a request JSON, a generated MATLAB script and invokes
//! `matlab -batch`. It never parses or edits `.slx` files itself; all model
//! operations go through `src/bridge/roxy_bridge.m` and official MATLAB APIs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::protocol::{
    BridgeCommand, BridgeDiagnostic, BridgeRequest, BridgeResponse, BridgeSeverity, BridgeStatus,
    PROTOCOL_VERSION, check_protocol_version,
};

const BRIDGE_SCRIPT: &str = include_str!("roxy_bridge.m");

static REQUEST_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug)]
pub struct BridgeRunner {
    matlab: String,
    timeout: Duration,
}

#[derive(Clone, Debug)]
pub struct BridgeRun {
    pub response: BridgeResponse,
    pub stdout: String,
    pub stderr: String,
}

impl Default for BridgeRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl BridgeRunner {
    pub fn new() -> Self {
        let matlab = std::env::var("ROXY_MATLAB")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "matlab".to_string());
        let timeout_secs = std::env::var("ROXY_MATLAB_TIMEOUT_SECS")
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(300);
        Self {
            matlab,
            timeout: Duration::from_secs(timeout_secs),
        }
    }

    pub fn with_matlab(matlab: impl Into<String>) -> Self {
        Self {
            matlab: matlab.into(),
            ..Self::new()
        }
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn matlab(&self) -> &str {
        &self.matlab
    }

    pub fn probe_environment(&self, workspace: &Path) -> BridgeRun {
        self.run_command(workspace, BridgeCommand::ProbeEnvironment)
    }

    pub fn import_component(
        &self,
        workspace: &Path,
        arxml_path: &Path,
        model_path: &Path,
        component: Option<&str>,
    ) -> BridgeRun {
        self.run_command(
            workspace,
            BridgeCommand::ImportComponent {
                arxml_path: path_text(arxml_path),
                model_path: path_text(model_path),
                component: component.map(str::to_string),
            },
        )
    }

    pub fn import_composition(
        &self,
        workspace: &Path,
        arxml_path: &Path,
        model_path: &Path,
        composition: &str,
    ) -> BridgeRun {
        self.run_command(
            workspace,
            BridgeCommand::ImportComposition {
                arxml_path: path_text(arxml_path),
                model_path: path_text(model_path),
                composition: Some(composition.to_string()),
            },
        )
    }

    pub fn read_model(&self, workspace: &Path, model_path: &Path) -> BridgeRun {
        self.run_command(
            workspace,
            BridgeCommand::ReadModel {
                model_path: path_text(model_path),
            },
        )
    }

    pub fn preview_update(
        &self,
        workspace: &Path,
        arxml_path: &Path,
        model_path: &Path,
        component: Option<&str>,
    ) -> BridgeRun {
        self.run_command(
            workspace,
            BridgeCommand::PreviewUpdate {
                arxml_path: path_text(arxml_path),
                model_path: path_text(model_path),
                component: component.map(str::to_string),
            },
        )
    }

    pub fn apply_update(
        &self,
        workspace: &Path,
        arxml_path: &Path,
        model_path: &Path,
        preview_token: &str,
        backup_path: &Path,
        component: Option<&str>,
    ) -> BridgeRun {
        self.apply_update_with_effective(
            workspace,
            arxml_path,
            None,
            model_path,
            preview_token,
            backup_path,
            component,
        )
    }

    pub fn apply_update_with_effective(
        &self,
        workspace: &Path,
        arxml_path: &Path,
        effective_arxml_path: Option<&Path>,
        model_path: &Path,
        preview_token: &str,
        backup_path: &Path,
        component: Option<&str>,
    ) -> BridgeRun {
        self.run_command(
            workspace,
            BridgeCommand::ApplyUpdate {
                arxml_path: path_text(arxml_path),
                model_path: path_text(model_path),
                preview_token: preview_token.to_string(),
                backup_path: path_text(backup_path),
                component: component.map(str::to_string),
                effective_arxml_path: effective_arxml_path.map(path_text),
            },
        )
    }

    pub fn update_properties(
        &self,
        workspace: &Path,
        arxml_path: &Path,
        model_path: &Path,
        backup_path: &Path,
        root_path: Option<&str>,
        category: Option<&str>,
        package: Option<&str>,
    ) -> BridgeRun {
        self.run_command(
            workspace,
            BridgeCommand::UpdateProperties {
                arxml_path: path_text(arxml_path),
                model_path: path_text(model_path),
                backup_path: path_text(backup_path),
                root_path: root_path.map(str::to_string),
                category: category.map(str::to_string),
                package: package.map(str::to_string),
            },
        )
    }

    pub fn run_command(&self, workspace: &Path, command: BridgeCommand) -> BridgeRun {
        let request_id = next_request_id();
        let request = BridgeRequest {
            protocol_version: PROTOCOL_VERSION,
            request_id: request_id.clone(),
            workspace: path_text(workspace),
            command,
        };
        if let Err(error) = request.validate() {
            return synthetic_run(
                &request_id,
                "RXB-0006",
                error,
                "Check the Bridge request paths and token.",
            );
        }
        if let Err(error) = fs::create_dir_all(workspace) {
            return synthetic_run(
                &request_id,
                "RXB-0006",
                format!(
                    "Could not create the MATLAB Bridge workspace {}: {error}",
                    workspace.display()
                ),
                "Choose a writable workspace directory.",
            );
        }
        let request_path = workspace.join("request.json");
        let response_path = workspace.join("response.json");
        let script_path = workspace.join("roxy_bridge.m");
        let stdout_path = workspace.join("matlab-stdout.log");
        let stderr_path = workspace.join("matlab-stderr.log");
        let request_text = match serde_json::to_string_pretty(&request) {
            Ok(text) => text,
            Err(error) => {
                return synthetic_run(
                    &request_id,
                    "RXB-0006",
                    format!("Could not serialize the Bridge request: {error}"),
                    "",
                );
            }
        };
        let _ = fs::remove_file(&response_path);
        if let Err(error) = fs::write(&script_path, BRIDGE_SCRIPT) {
            return synthetic_run(
                &request_id,
                "RXB-0006",
                format!(
                    "Could not write the MATLAB Bridge script {}: {error}",
                    script_path.display()
                ),
                "Choose a writable workspace directory.",
            );
        }
        if let Err(error) = fs::write(&request_path, request_text) {
            return synthetic_run(
                &request_id,
                "RXB-0006",
                format!(
                    "Could not write the MATLAB Bridge request {}: {error}",
                    request_path.display()
                ),
                "Choose a writable workspace directory.",
            );
        }
        let stdout_file = match fs::File::create(&stdout_path) {
            Ok(file) => file,
            Err(error) => {
                return synthetic_run(
                    &request_id,
                    "RXB-0006",
                    format!("Could not create MATLAB stdout log: {error}"),
                    "",
                );
            }
        };
        let stderr_file = match fs::File::create(&stderr_path) {
            Ok(file) => file,
            Err(error) => {
                return synthetic_run(
                    &request_id,
                    "RXB-0006",
                    format!("Could not create MATLAB stderr log: {error}"),
                    "",
                );
            }
        };
        let script_call = format!(
            "addpath('{}'); roxy_bridge('{}','{}')",
            matlab_escape(&path_text(workspace)),
            matlab_escape(&path_text(&request_path)),
            matlab_escape(&path_text(&response_path))
        );
        let mut process = matlab_command(&self.matlab, &script_call);
        process
            .current_dir(workspace)
            .stdin(Stdio::null())
            .stdout(Stdio::from(stdout_file))
            .stderr(Stdio::from(stderr_file));
        let mut child = match process.spawn() {
            Ok(child) => child,
            Err(error) => {
                let detail = if error.kind() == std::io::ErrorKind::NotFound {
                    format!(
                        "MATLAB executable '{}' was not found. Install MATLAB or set ROXY_MATLAB to matlab.exe.",
                        self.matlab
                    )
                } else {
                    format!(
                        "Could not start MATLAB executable '{}': {error}",
                        self.matlab
                    )
                };
                return synthetic_run(
                    &request_id,
                    "RXB-0001",
                    detail,
                    "Verify MATLAB, Simulink and AUTOSAR Blockset; set ROXY_MATLAB to the matlab executable if needed.",
                );
            }
        };
        let started = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => {
                    if started.elapsed() > self.timeout {
                        let _ = child.kill();
                        let _ = child.wait();
                        break None;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return synthetic_run(
                        &request_id,
                        "RXB-0002",
                        format!("Could not wait for MATLAB: {error}"),
                        "",
                    );
                }
            }
        };
        let stdout = fs::read_to_string(&stdout_path).unwrap_or_default();
        let stderr = fs::read_to_string(&stderr_path).unwrap_or_default();
        if status.is_none() {
            return BridgeRun {
                response: synthetic_response(
                    &request_id,
                    "RXB-0004",
                    format!(
                        "MATLAB Bridge command timed out after {} seconds.",
                        self.timeout.as_secs()
                    ),
                    "Increase ROXY_MATLAB_TIMEOUT_SECS or check MATLAB startup diagnostics.",
                ),
                stdout,
                stderr,
            };
        }
        let response_text = match fs::read_to_string(&response_path) {
            Ok(text) => text,
            Err(error) => {
                let exit = status
                    .map(|status| {
                        status
                            .code()
                            .map_or("unknown".into(), |code| code.to_string())
                    })
                    .unwrap_or_else(|| "unknown".into());
                let tail = tail_text(&stderr, 600);
                return BridgeRun {
                    response: synthetic_response(
                        &request_id,
                        "RXB-0002",
                        format!(
                            "MATLAB finished without a Bridge response (exit {exit}): {error}. {tail}"
                        ),
                        "Inspect matlab-stderr.log in the Bridge workspace.",
                    ),
                    stdout,
                    stderr,
                };
            }
        };
        let response: BridgeResponse = match serde_json::from_str(&response_text) {
            Ok(response) => response,
            Err(error) => {
                return BridgeRun {
                    response: synthetic_response(
                        &request_id,
                        "RXB-0002",
                        format!("MATLAB Bridge response was not valid JSON: {error}"),
                        "Inspect response.json in the Bridge workspace.",
                    ),
                    stdout,
                    stderr,
                };
            }
        };
        if let Err(error) = check_protocol_version(response.protocol_version) {
            return BridgeRun {
                response: synthetic_response(&request_id, "RXB-0003", error, ""),
                stdout,
                stderr,
            };
        }
        if response.request_id != request_id {
            return BridgeRun {
                response: synthetic_response(
                    &request_id,
                    "RXB-0003",
                    format!(
                        "MATLAB Bridge response request id '{}' does not match '{}'.",
                        response.request_id, request_id
                    ),
                    "",
                ),
                stdout,
                stderr,
            };
        }
        BridgeRun {
            response,
            stdout,
            stderr,
        }
    }
}

fn matlab_command(program: &str, script: &str) -> Command {
    let lower = program.to_ascii_lowercase();
    if lower.ends_with(".cmd") || lower.ends_with(".bat") {
        let mut command = Command::new("cmd");
        command.arg("/C").arg(program).args(["-batch", script]);
        command
    } else {
        let mut command = Command::new(program);
        command.args(["-batch", script]);
        command
    }
}

fn matlab_escape(text: &str) -> String {
    text.replace('\\', "/").replace('\'', "''")
}

fn path_text(path: &Path) -> String {
    path.display().to_string()
}

fn next_request_id() -> String {
    let counter = REQUEST_COUNTER.fetch_add(1, Ordering::SeqCst);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    format!("roxy-{}-{millis}-{counter}", std::process::id())
}

fn synthetic_response(
    request_id: &str,
    code: &str,
    message: impl Into<String>,
    suggestion: impl Into<String>,
) -> BridgeResponse {
    let suggestion = suggestion.into();
    BridgeResponse {
        protocol_version: PROTOCOL_VERSION,
        request_id: request_id.to_string(),
        status: BridgeStatus::Failed,
        environment: None,
        diagnostics: vec![BridgeDiagnostic {
            code: code.to_string(),
            severity: BridgeSeverity::Error,
            message: message.into(),
            object_path: None,
            suggestion: (!suggestion.is_empty()).then_some(suggestion),
        }],
        payload: None,
    }
}

fn synthetic_run(
    request_id: &str,
    code: &str,
    message: impl Into<String>,
    suggestion: impl Into<String>,
) -> BridgeRun {
    BridgeRun {
        response: synthetic_response(request_id, code, message, suggestion),
        stdout: String::new(),
        stderr: String::new(),
    }
}

fn tail_text(text: &str, limit: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= limit {
        return trimmed.to_string();
    }
    let skip = trimmed.chars().count() - limit;
    trimmed.chars().skip(skip).collect()
}

/// Default backup path beside the model, preserving its extension.
pub fn default_backup_path(model_path: &Path) -> PathBuf {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let stem = model_path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "model".into());
    let extension = model_path
        .extension()
        .map(|extension| extension.to_string_lossy().into_owned())
        .unwrap_or_else(|| "slx".into());
    let name = format!("{stem}.backup-{millis}.{extension}");
    model_path
        .parent()
        .map(|parent| parent.join(&name))
        .unwrap_or_else(|| PathBuf::from(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_matlab_produces_an_actionable_diagnostic() {
        let runner = BridgeRunner {
            matlab: "definitely-not-a-real-matlab-binary-roxy".into(),
            timeout: Duration::from_secs(2),
        };
        let workspace =
            std::env::temp_dir().join(format!("roxy-bridge-missing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&workspace);
        let run = runner.probe_environment(&workspace);
        assert_eq!(run.response.status, BridgeStatus::Failed);
        assert!(run.response.has_errors());
        assert!(
            run.response
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "RXB-0001"),
            "{:?}",
            run.response.diagnostics
        );
        let _ = fs::remove_dir_all(&workspace);
    }

    #[cfg(windows)]
    #[test]
    fn fake_command_without_response_is_reported_as_failed() {
        let workspace =
            std::env::temp_dir().join(format!("roxy-bridge-fake-{}", std::process::id()));
        let _ = fs::remove_dir_all(&workspace);
        fs::create_dir_all(&workspace).expect("workspace");
        let fake = workspace.join("fake-matlab.cmd");
        fs::write(&fake, "@echo off\r\nexit /b 7\r\n").expect("fake script");
        let runner = BridgeRunner {
            matlab: fake.display().to_string(),
            timeout: Duration::from_secs(5),
        };
        let run = runner.probe_environment(&workspace.join("run"));
        assert_eq!(run.response.status, BridgeStatus::Failed);
        assert!(
            run.response
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "RXB-0002"),
            "{:?}",
            run.response.diagnostics
        );
        let _ = fs::remove_dir_all(&workspace);
    }

    #[test]
    fn default_backup_path_sits_beside_the_model() {
        let path = Path::new("C:/work/Swc.slx");
        let backup = default_backup_path(path);
        assert_eq!(backup.parent(), path.parent());
        let name = backup.file_name().expect("name").to_string_lossy();
        assert!(name.starts_with("Swc.backup-"), "{name}");
        assert!(name.ends_with(".slx"), "{name}");
    }
}
