//! Optional MATLAB/Simulink Bridge contract.
//!
//! Phase 0 defines the request/response protocol only. This module never starts
//! MATLAB, reads or modifies `.slx` files, or embeds MATLAB runtime details in
//! the AUTOSAR domain model. The process runner and MATLAB-side scripts arrive
//! in Phase 2/4 and must implement this contract.

pub mod protocol;
