//! New-domain state stored beside the communication and generated interface
//! models in `.raproj`.
//!
//! Keeping these containers separate from `Project::comm` (the communication
//! snapshot) and `Project::model` (the generated interface projection) lets the
//! existing import/re-read and generation paths stay stable while Phase 1-4
//! add first-class domain objects.

use serde::{Deserialize, Serialize};

use super::behavior::BehaviorState;
use super::dictionary::DictionaryState;
use super::mapping::MappingState;
use super::software::SoftwareState;

/// Domain state introduced in project format version 7. Every field defaults
/// so version 1-6 project files load without conversion of their existing data.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectDomains {
    #[serde(default)]
    pub dictionary: DictionaryState,
    #[serde(default)]
    pub software: SoftwareState,
    #[serde(default)]
    pub mapping: MappingState,
    #[serde(default)]
    pub behavior: BehaviorState,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_domain_state_roundtrips_as_an_object() {
        let state = ProjectDomains::default();
        let text = serde_json::to_string(&state).expect("serialize");
        assert_eq!(
            text,
            "{\"dictionary\":{},\"software\":{},\"mapping\":{},\"behavior\":{}}"
        );
        let back: ProjectDomains = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(back, state);
    }

    #[test]
    fn missing_domain_fields_use_empty_defaults() {
        let state: ProjectDomains = serde_json::from_str("{}").expect("deserialize");
        assert_eq!(state, ProjectDomains::default());
        let partial: ProjectDomains =
            serde_json::from_str("{\"dictionary\":{}}").expect("deserialize");
        assert_eq!(partial, ProjectDomains::default());
    }
}
