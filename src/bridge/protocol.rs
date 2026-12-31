//! JSON protocol exchanged between roxy and the optional MATLAB Bridge script.

use serde::{Deserialize, Serialize};

/// Version of the request/response JSON contract. Bump when a frame changes
/// incompatibly; both sides reject a different version with a diagnostic.
pub const PROTOCOL_VERSION: u32 = 1;

/// One command sent to the MATLAB Bridge process.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BridgeRequest {
    pub protocol_version: u32,
    pub request_id: String,
    /// Temporary workspace directory the MATLAB process may use for scripts,
    /// request/response files and preview artifacts.
    pub workspace: String,
    pub command: BridgeCommand,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BridgeCommand {
    /// Detect MATLAB version, installed products and license availability.
    ProbeEnvironment,
    /// Create or refresh a Simulink model from an exported SWC ARXML file.
    ImportComponent {
        arxml_path: String,
        model_path: String,
        #[serde(default)]
        component: Option<String>,
    },
    /// Create a System Composer / Software Composition model from an exported
    /// System Description or Composition ARXML file.
    ImportComposition {
        arxml_path: String,
        model_path: String,
        #[serde(default)]
        composition: Option<String>,
    },
    /// Read the model's current AUTOSAR state through official MATLAB APIs.
    ReadModel { model_path: String },
    /// Ask MATLAB for a read-only update plan and preview token; never writes
    /// the model.
    PreviewUpdate {
        arxml_path: String,
        model_path: String,
        #[serde(default)]
        component: Option<String>,
    },
    /// Apply a previously previewed update after writing a backup of the model.
    ApplyUpdate {
        arxml_path: String,
        model_path: String,
        preview_token: String,
        backup_path: String,
        #[serde(default)]
        component: Option<String>,
        /// Optional merged ARXML produced by selective sync. The preview token
        /// still covers the original `arxml_path` and model.
        #[serde(default)]
        effective_arxml_path: Option<String>,
    },
    /// Update AUTOSAR properties (component properties, data dictionary
    /// metadata, etc.) from ARXML without changing the Simulink architecture.
    UpdateProperties {
        arxml_path: String,
        model_path: String,
        backup_path: String,
        #[serde(default)]
        root_path: Option<String>,
        #[serde(default)]
        category: Option<String>,
        #[serde(default)]
        package: Option<String>,
    },
}

/// Outcome of a Bridge command. `Ok` is the only success status; `NeedsReview`
/// means the command ran but produced reviewable differences or warnings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BridgeStatus {
    Ok,
    NeedsReview,
    Failed,
    Unsupported,
    Cancelled,
}

/// Environment facts detected by `ProbeEnvironment` before any model work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeEnvironment {
    pub matlab_version: String,
    pub matlab_release: String,
    pub platform: String,
    pub autosar_blockset: bool,
    pub simulink: bool,
    pub license_ok: bool,
    /// Feature names probed through official APIs, for example
    /// `arxml.importer`, `createComponentAsModel` or `updateModel`.
    #[serde(default)]
    pub capabilities: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BridgeSeverity {
    Error,
    Warning,
    Info,
}

/// A machine-readable Bridge finding, separate from the core domain diagnostic
/// list until the caller maps it into the project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeDiagnostic {
    pub code: String,
    pub severity: BridgeSeverity,
    pub message: String,
    #[serde(default)]
    pub object_path: Option<String>,
    #[serde(default)]
    pub suggestion: Option<String>,
}

/// One response frame written by the MATLAB process.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BridgeResponse {
    pub protocol_version: u32,
    pub request_id: String,
    pub status: BridgeStatus,
    #[serde(default)]
    pub environment: Option<BridgeEnvironment>,
    #[serde(default)]
    pub diagnostics: Vec<BridgeDiagnostic>,
    #[serde(default)]
    pub payload: Option<serde_json::Value>,
}

impl BridgeResponse {
    /// Only `Ok` means the requested operation succeeded without review.
    pub fn is_success(&self) -> bool {
        self.status == BridgeStatus::Ok
    }

    /// True when the response carries at least one error diagnostic.
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == BridgeSeverity::Error)
    }
}

/// Reject a protocol version this build cannot speak.
pub fn check_protocol_version(version: u32) -> Result<(), String> {
    if version == PROTOCOL_VERSION {
        Ok(())
    } else {
        Err(format!(
            "MATLAB Bridge protocol version {version} is not supported; this build expects version {PROTOCOL_VERSION}."
        ))
    }
}

impl BridgeRequest {
    pub fn validate(&self) -> Result<(), String> {
        check_protocol_version(self.protocol_version)?;
        if self.request_id.trim().is_empty() {
            return Err("A MATLAB Bridge request needs a request id.".into());
        }
        if self.workspace.trim().is_empty() {
            return Err("A MATLAB Bridge request needs a workspace directory.".into());
        }
        let required = match &self.command {
            BridgeCommand::ProbeEnvironment => vec![],
            BridgeCommand::ImportComponent {
                arxml_path,
                model_path,
                ..
            }
            | BridgeCommand::ImportComposition {
                arxml_path,
                model_path,
                ..
            }
            | BridgeCommand::PreviewUpdate {
                arxml_path,
                model_path,
                ..
            } => vec![arxml_path.as_str(), model_path.as_str()],
            BridgeCommand::ReadModel { model_path } => vec![model_path.as_str()],
            BridgeCommand::UpdateProperties {
                arxml_path,
                model_path,
                backup_path,
                ..
            } => vec![
                arxml_path.as_str(),
                model_path.as_str(),
                backup_path.as_str(),
            ],
            BridgeCommand::ApplyUpdate {
                arxml_path,
                model_path,
                preview_token,
                backup_path,
                effective_arxml_path,
                ..
            } => {
                let mut required = vec![
                    arxml_path.as_str(),
                    model_path.as_str(),
                    preview_token.as_str(),
                    backup_path.as_str(),
                ];
                if let Some(effective) = effective_arxml_path {
                    required.push(effective.as_str());
                }
                required
            }
        };
        if required.iter().any(|value| value.trim().is_empty()) {
            return Err("A MATLAB Bridge command is missing a required path or token.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_version_is_checked_on_both_sides() {
        assert!(check_protocol_version(PROTOCOL_VERSION).is_ok());
        let error = check_protocol_version(PROTOCOL_VERSION + 1).expect_err("reject newer");
        assert!(error.contains("not supported"), "{error}");
    }

    #[test]
    fn request_roundtrips_through_json() {
        let request = BridgeRequest {
            protocol_version: PROTOCOL_VERSION,
            request_id: "req-1".into(),
            workspace: "bridge-work".into(),
            command: BridgeCommand::ApplyUpdate {
                arxml_path: "Swc.arxml".into(),
                model_path: "Swc.slx".into(),
                preview_token: "preview-1".into(),
                backup_path: "Swc.backup.slx".into(),
                component: None,
                effective_arxml_path: None,
            },
        };
        let text = serde_json::to_string(&request).expect("serialize");
        let back: BridgeRequest = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(back, request);
        assert!(back.validate().is_ok());
    }

    #[test]
    fn request_validation_rejects_missing_paths_and_tokens() {
        let mut request = BridgeRequest {
            protocol_version: PROTOCOL_VERSION,
            request_id: "req-1".into(),
            workspace: "bridge-work".into(),
            command: BridgeCommand::ApplyUpdate {
                arxml_path: "Swc.arxml".into(),
                model_path: "Swc.slx".into(),
                preview_token: String::new(),
                backup_path: "Swc.backup.slx".into(),
                component: None,
                effective_arxml_path: None,
            },
        };
        assert!(request.validate().is_err());
        request.command = BridgeCommand::ProbeEnvironment;
        assert!(request.validate().is_ok());
        request.protocol_version = PROTOCOL_VERSION + 1;
        assert!(request.validate().is_err());
    }

    #[test]
    fn composition_and_property_commands_validate_required_paths() {
        let mut request = BridgeRequest {
            protocol_version: PROTOCOL_VERSION,
            request_id: "req-comp".into(),
            workspace: "bridge-work".into(),
            command: BridgeCommand::ImportComposition {
                arxml_path: "System.arxml".into(),
                model_path: "Composition.slx".into(),
                composition: Some("/SoftwareComponents/VehicleComposition".into()),
            },
        };
        assert!(request.validate().is_ok());
        request.command = BridgeCommand::ImportComposition {
            arxml_path: "System.arxml".into(),
            model_path: String::new(),
            composition: None,
        };
        assert!(request.validate().is_err());
        request.command = BridgeCommand::UpdateProperties {
            arxml_path: "System.arxml".into(),
            model_path: "Controller.slx".into(),
            backup_path: "Controller.backup.slx".into(),
            root_path: Some("/DataDictionary/Interfaces/SpeedInterface".into()),
            category: Some("SenderReceiverInterface".into()),
            package: None,
        };
        assert!(request.validate().is_ok());
        request.command = BridgeCommand::UpdateProperties {
            arxml_path: "System.arxml".into(),
            model_path: "Controller.slx".into(),
            backup_path: String::new(),
            root_path: None,
            category: None,
            package: None,
        };
        assert!(request.validate().is_err());
    }

    #[test]
    fn response_roundtrips_with_environment_and_diagnostics() {
        let response = BridgeResponse {
            protocol_version: PROTOCOL_VERSION,
            request_id: "req-1".into(),
            status: BridgeStatus::NeedsReview,
            environment: Some(BridgeEnvironment {
                matlab_version: "26.2".into(),
                matlab_release: "R2026b".into(),
                platform: "win64".into(),
                autosar_blockset: true,
                simulink: true,
                license_ok: true,
                capabilities: vec!["arxml.importer".into(), "updateModel".into()],
            }),
            diagnostics: vec![BridgeDiagnostic {
                code: "RXB-2001".into(),
                severity: BridgeSeverity::Warning,
                message: "Model differs from the previewed update.".into(),
                object_path: Some("/Swc/Port".into()),
                suggestion: Some("Run PreviewUpdate again.".into()),
            }],
            payload: Some(serde_json::json!({ "changed": 2 })),
        };
        let text = serde_json::to_string(&response).expect("serialize");
        let back: BridgeResponse = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(back, response);
        assert!(!back.is_success());
        assert!(!back.has_errors());
    }

    #[test]
    fn failure_statuses_are_not_success_and_error_diagnostics_are_visible() {
        let response = BridgeResponse {
            protocol_version: PROTOCOL_VERSION,
            request_id: "req-1".into(),
            status: BridgeStatus::Failed,
            environment: None,
            diagnostics: vec![BridgeDiagnostic {
                code: "RXB-1006".into(),
                severity: BridgeSeverity::Error,
                message: "Backup could not be written.".into(),
                object_path: None,
                suggestion: None,
            }],
            payload: None,
        };
        assert!(!response.is_success());
        assert!(response.has_errors());
        let failed = BridgeResponse {
            status: BridgeStatus::Ok,
            diagnostics: vec![],
            ..response
        };
        assert!(failed.is_success());
    }
}
