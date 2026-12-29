//! Independent data dictionary domain (Phase 1+ placeholder).
//!
//! Phase 0 fixes the module boundary: persistent dictionary objects (ADT/IDT,
//! mapping sets, compu methods, units, constants, parameters and interfaces)
//! belong here, separate from the communication matrix and the generated
//! `IfModel` projection. Objects will carry `ObjectMetadata` from
//! `model::ownership` and use stable identities instead of display names.

use serde::{Deserialize, Serialize};

/// Persistent dictionary state stored in `.raproj` under `domains.dictionary`.
/// The empty default is the migration path from project format versions 1-6.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryState {}
