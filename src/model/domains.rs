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

/// Domain state persisted beside the communication and generated interface
/// models in `.raproj`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectDomains {
    pub dictionary: DictionaryState,
    pub software: SoftwareState,
    pub mapping: MappingState,
    pub behavior: BehaviorState,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_domain_state_roundtrips_as_an_object() {
        let state = ProjectDomains::default();
        let text = serde_json::to_string(&state).expect("serialize");
        assert!(text.contains("\"dictionary\""), "{text}");
        assert!(text.contains("\"software\""), "{text}");
        assert!(text.contains("\"mapping\":"), "{text}");
        assert!(text.contains("\"mappings\":[]"), "{text}");
        assert!(text.contains("\"behavior\":"), "{text}");
        assert!(text.contains("\"runnables\":[]"), "{text}");
        assert!(text.contains("\"next_identity\":0"), "{text}");
        let back: ProjectDomains = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(back, state);
    }

    #[test]
    fn missing_domain_fields_are_rejected() {
        assert!(serde_json::from_str::<ProjectDomains>("{}").is_err());
        assert!(serde_json::from_str::<ProjectDomains>("{\"dictionary\":{}}").is_err());
    }
}
