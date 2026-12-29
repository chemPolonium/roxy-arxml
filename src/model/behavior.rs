//! SWC InternalBehavior domain: runnables, events, data access, server call
//! points and service needs (Phase 4 placeholder).
//!
//! Algorithm implementation stays in Simulink; this domain stores the AUTOSAR
//! behavioral contract and its explicit references.

use serde::{Deserialize, Serialize};

/// Persistent behavior state stored in `.raproj` under `domains.behavior`.
/// The empty default is the migration path from project format versions 1-6.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BehaviorState {}
