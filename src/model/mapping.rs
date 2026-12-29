//! Cross-domain system mapping (Phase 3 placeholder).
//!
//! Planned relations connect SystemSignal, DataElement, Port/ComSpec,
//! Runnable DataAccess and external Simulink elements. They are explicit
//! many-to-many relations, not implied by names or a single parent field.

use serde::{Deserialize, Serialize};

/// Persistent mapping state stored in `.raproj` under `domains.mapping`.
/// The empty default is the migration path from project format versions 1-6.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MappingState {}
