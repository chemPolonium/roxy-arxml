//! Ownership and stable identity rules for domain objects.
//!
//! Phase 0 architecture contract shared by the future dictionary, software,
//! mapping and behavior domains. The communication matrix and generated
//! interface model keep their existing fields; new domains embed
//! [`ObjectMetadata`] and consult [`decide_update`] before replacing content.
//! This module contains no editor or importer logic.

use serde::{Deserialize, Serialize};

/// A project-persisted identity that survives rename, move, reload and
/// regeneration. It is allocated once and never derived from a display name or
/// an ARXML path.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StableId(String);

impl StableId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Who owns the content of an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnershipKind {
    /// Created and edited by the engineer in roxy.
    Manual,
    /// Produced by a roxy generator, for example from the communication matrix.
    Generated,
    /// Read from an external AUTOSAR file and owned by that import source.
    Imported,
    /// Synchronized from an external tool, for example a future MATLAB model.
    ExternalSync,
}

impl OwnershipKind {
    pub fn is_manual(self) -> bool {
        matches!(self, Self::Manual)
    }
}

/// Where an object came from and which content the owner last wrote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ownership {
    pub kind: OwnershipKind,
    #[serde(default)]
    pub source_file: Option<String>,
    #[serde(default)]
    pub arxml_path: Option<String>,
    #[serde(default)]
    pub generator: Option<String>,
    /// Fingerprint of the content the owner last wrote at creation or update.
    /// When the current content differs, the object has local modifications.
    #[serde(default)]
    pub baseline: Option<String>,
}

impl Ownership {
    pub fn manual() -> Self {
        Self {
            kind: OwnershipKind::Manual,
            source_file: None,
            arxml_path: None,
            generator: None,
            baseline: None,
        }
    }

    pub fn generated(generator: impl Into<String>, baseline: impl Into<String>) -> Self {
        Self {
            kind: OwnershipKind::Generated,
            source_file: None,
            arxml_path: None,
            generator: Some(generator.into()),
            baseline: Some(baseline.into()),
        }
    }

    pub fn imported(
        source_file: impl Into<String>,
        arxml_path: Option<String>,
        baseline: impl Into<String>,
    ) -> Self {
        Self {
            kind: OwnershipKind::Imported,
            source_file: Some(source_file.into()),
            arxml_path,
            generator: None,
            baseline: Some(baseline.into()),
        }
    }

    pub fn external_sync(tool: impl Into<String>, baseline: impl Into<String>) -> Self {
        Self {
            kind: OwnershipKind::ExternalSync,
            source_file: None,
            arxml_path: None,
            generator: Some(tool.into()),
            baseline: Some(baseline.into()),
        }
    }
}

/// Identity plus ownership stored on a new-domain object.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectMetadata {
    pub stable_id: StableId,
    pub ownership: Ownership,
}

/// What an import, regeneration or external synchronization may do to an
/// existing object. The caller turns `Conflict`, `Orphan` and `KeepLocal` that
/// collide with an incoming object into diagnostics or review rows; nothing is
/// overwritten silently.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateDecision {
    /// No existing object and the source produces one.
    Create,
    /// Existing and incoming content are identical.
    NoChange,
    /// Existing object is unmodified and the source has newer content.
    Update,
    /// Existing manual or locally edited object must be retained.
    KeepLocal,
    /// Locally modified object and changed source disagree.
    Conflict,
    /// The source no longer produces the object; keep it for review as orphaned.
    Orphan,
}

/// Decide what an incoming update may do.
///
/// `existing` is the stored ownership (`None` when the object is new),
/// `local_modified` says whether the current content differs from
/// `ownership.baseline`, and `incoming` is the incoming content fingerprint
/// (`None` when the source no longer produces this object).
pub fn decide_update(
    existing: Option<&Ownership>,
    local_modified: bool,
    incoming: Option<&str>,
) -> UpdateDecision {
    let Some(ownership) = existing else {
        return if incoming.is_some() {
            UpdateDecision::Create
        } else {
            UpdateDecision::NoChange
        };
    };
    if ownership.kind.is_manual() {
        // Manual objects are never overwritten or deleted by a generator,
        // importer or external synchronization.
        return UpdateDecision::KeepLocal;
    }
    let Some(incoming) = incoming else {
        return UpdateDecision::Orphan;
    };
    if ownership.baseline.as_deref() == Some(incoming) {
        return if local_modified {
            UpdateDecision::KeepLocal
        } else {
            UpdateDecision::NoChange
        };
    }
    if local_modified {
        UpdateDecision::Conflict
    } else {
        UpdateDecision::Update
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_objects_are_created_only_when_the_source_produces_them() {
        assert_eq!(
            decide_update(None, false, Some("hash-1")),
            UpdateDecision::Create
        );
        assert_eq!(decide_update(None, false, None), UpdateDecision::NoChange);
    }

    #[test]
    fn manual_objects_are_never_overwritten_or_deleted() {
        let manual = Ownership::manual();
        for local_modified in [false, true] {
            assert_eq!(
                decide_update(Some(&manual), local_modified, Some("hash-1")),
                UpdateDecision::KeepLocal
            );
            assert_eq!(
                decide_update(Some(&manual), local_modified, None),
                UpdateDecision::KeepLocal
            );
        }
    }

    #[test]
    fn generated_objects_follow_the_non_destructive_update_table() {
        let generated = Ownership::generated("matrix-interface", "hash-1");
        assert_eq!(
            decide_update(Some(&generated), false, Some("hash-1")),
            UpdateDecision::NoChange
        );
        assert_eq!(
            decide_update(Some(&generated), true, Some("hash-1")),
            UpdateDecision::KeepLocal
        );
        assert_eq!(
            decide_update(Some(&generated), false, Some("hash-2")),
            UpdateDecision::Update
        );
        assert_eq!(
            decide_update(Some(&generated), true, Some("hash-2")),
            UpdateDecision::Conflict
        );
        assert_eq!(
            decide_update(Some(&generated), false, None),
            UpdateDecision::Orphan
        );
        assert_eq!(
            decide_update(Some(&generated), true, None),
            UpdateDecision::Orphan
        );
    }

    #[test]
    fn imported_and_external_sync_objects_use_the_same_protection() {
        let imported =
            Ownership::imported("supplier.arxml", Some("/Packages/Swc".into()), "hash-1");
        assert_eq!(
            decide_update(Some(&imported), false, Some("hash-2")),
            UpdateDecision::Update
        );
        assert_eq!(
            decide_update(Some(&imported), true, Some("hash-2")),
            UpdateDecision::Conflict
        );
        let synced = Ownership::external_sync("matlab-bridge", "state-1");
        assert_eq!(
            decide_update(Some(&synced), true, Some("state-1")),
            UpdateDecision::KeepLocal
        );
        assert_eq!(
            decide_update(Some(&synced), false, Some("state-2")),
            UpdateDecision::Update
        );
    }

    #[test]
    fn metadata_roundtrips_through_json() {
        let metadata = ObjectMetadata {
            stable_id: StableId::new("dict:type:01"),
            ownership: Ownership::generated("matrix-interface", "hash-1"),
        };
        let text = serde_json::to_string(&metadata).expect("serialize");
        let back: ObjectMetadata = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(back, metadata);
        assert_eq!(back.stable_id.as_str(), "dict:type:01");
    }
}
