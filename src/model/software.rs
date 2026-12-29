//! Software architecture domain: SWC types, ports, compositions, connectors and
//! ECU deployment (Phase 1/3 placeholder).
//!
//! Phase 0 fixes the module boundary. Persistent software objects will be
//! independent of `IfModel` and `Comm`; object metadata and update decisions
//! come from `model::ownership`.

use serde::{Deserialize, Serialize};

/// Persistent software state stored in `.raproj` under `domains.software`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoftwareState {}
