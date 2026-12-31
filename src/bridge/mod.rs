//! Optional MATLAB/Simulink Bridge.
//!
//! The protocol, generated MATLAB script, process runner and read-only model
//! comparison live here. The core domain model never requires MATLAB; every
//! bridge operation reports explicit diagnostics when MATLAB is unavailable.

pub mod protocol;
pub mod runner;
pub mod sync;
