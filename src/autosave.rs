//! Crash-recovery autosave beside a `.raproj` project file.

use std::path::{Path, PathBuf};

use crate::model::Project;

pub fn autosave_path(project_path: &Path) -> PathBuf {
    let name = project_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project.raproj".into());
    project_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("{name}.autosave"))
}

pub fn has_autosave(project_path: &Path) -> bool {
    autosave_path(project_path).is_file()
}

pub fn write_autosave(project_path: &Path, project: &Project) -> Result<PathBuf, String> {
    let path = autosave_path(project_path);
    let text = crate::project::to_json(project)?;
    let temp = path.with_extension("autosave.tmp");
    std::fs::write(&temp, text)
        .map_err(|error| format!("Could not write autosave {}: {error}", temp.display()))?;
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    std::fs::rename(&temp, &path).map_err(|error| {
        let _ = std::fs::remove_file(&temp);
        format!("Could not finalize autosave {}: {error}", path.display())
    })?;
    Ok(path)
}

pub fn recover_autosave(project_path: &Path) -> Result<Project, String> {
    let path = autosave_path(project_path);
    if !path.is_file() {
        return Err(format!(
            "No autosave exists for {}.",
            project_path.display()
        ));
    }
    let mut project = crate::project::load(&path)?;
    project.path = Some(project_path.to_path_buf());
    project.dirty = true;
    project.log(
        crate::model::Phase::Import,
        format!("Recovered autosaved project from {}.", path.display()),
    );
    Ok(project)
}

pub fn clear_autosave(project_path: &Path) -> Result<(), String> {
    let path = autosave_path(project_path);
    if path.is_file() {
        std::fs::remove_file(&path)
            .map_err(|error| format!("Could not remove autosave {}: {error}", path.display()))?;
    }
    Ok(())
}

/// Recover an autosave and commit it back to the requested project file.
pub fn recover_to_project(project_path: &Path) -> Result<String, String> {
    let project = recover_autosave(project_path)?;
    crate::project::save(project_path, &project)?;
    clear_autosave(project_path)?;
    Ok(format!(
        "Recovered autosave into {} ({} components, {} dictionary types).",
        project_path.display(),
        project.domains.software.components.len(),
        project.domains.dictionary.data_types.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autosave_roundtrips_and_recovery_clears_the_snapshot() {
        let dir = std::env::temp_dir().join(format!("roxy-autosave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let project_path = dir.join("Demo.raproj");
        let mut project =
            crate::domain_export::sample_system_project(crate::model::SchemaVersion::R21_11);
        project.name = "Demo".into();
        crate::project::save(&project_path, &project).expect("save project");
        // Simulate an unsaved edit before writing the autosave.
        project.name = "DemoRecovered".into();
        project
            .domains
            .software
            .components
            .iter_mut()
            .find(|component| component.name == "Display")
            .expect("Display")
            .description = Some("recovered edit".into());
        let autosave = write_autosave(&project_path, &project).expect("autosave");
        assert!(has_autosave(&project_path));
        assert!(autosave.is_file());
        let recovered = recover_autosave(&project_path).expect("recover");
        assert_eq!(recovered.name, "DemoRecovered");
        assert_eq!(
            recovered
                .domains
                .software
                .components
                .iter()
                .find(|component| component.name == "Display")
                .and_then(|component| component.description.as_deref()),
            Some("recovered edit")
        );
        assert!(recovered.dirty);
        let message = recover_to_project(&project_path).expect("recover to project");
        assert!(message.contains("Recovered autosave"));
        assert!(!has_autosave(&project_path));
        let saved = crate::project::load(&project_path).expect("load recovered");
        assert_eq!(saved.name, "DemoRecovered");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
