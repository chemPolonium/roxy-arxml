//! One entry point for communication-matrix files, whatever their format.
//!
//! ARXML and DBC describe the same model but are read by different parsers. A
//! project keeps the paths it came from, so reopening has to dispatch on the
//! file extension without the caller remembering which importer it used.

use std::path::{Path, PathBuf};

use crate::arxml::{self, Import};

/// Read matrix files as one model. ARXML files may be read together; a DBC is
/// one self-contained network and is read alone.
pub fn parse_files(paths: &[PathBuf]) -> Result<Import, String> {
    if paths.is_empty() {
        return Err("No matrix file was given.".into());
    }
    let dbc = paths.iter().filter(|path| is_dbc_path(path)).count();
    if dbc == 0 {
        let fibex: Vec<&PathBuf> = paths.iter().filter(|path| is_fibex_path(path)).collect();
        if fibex.is_empty() {
            return arxml::parse_files(paths);
        }
        if fibex.len() != paths.len() {
            return Err(
                "A FIBEX XML file and an ARXML/DBC file describe separate inputs; import them in separate steps."
                    .into(),
            );
        }
        if paths.len() > 1 {
            return Err("Import one FIBEX XML file at a time.".into());
        }
        return crate::fibex_import::parse_file(&paths[0]);
    }
    if dbc != paths.len() {
        return Err(
            "A DBC and an ARXML file describe separate matrices; import them in separate steps."
                .into(),
        );
    }
    if paths.len() > 1 {
        return Err("Import one DBC file at a time; one DBC is one CAN network.".into());
    }
    crate::dbc_import::parse_file(&paths[0])
}

/// Read already-loaded entries (the CLI reads paths through this). A DBC is
/// detected by its extension, or by its content when it arrives on stdin.
pub fn parse_entries(entries: &[(String, String)]) -> Result<Import, String> {
    if entries.is_empty() {
        return Err("No matrix file was given.".into());
    }
    let dbc = entries
        .iter()
        .filter(|(name, text)| is_dbc_path(Path::new(name)) || looks_like_dbc(name, text))
        .count();
    if dbc == 0 {
        let fibex: Vec<&(String, String)> = entries
            .iter()
            .filter(|(_, text)| crate::fibex_import::is_fibex_text(text))
            .collect();
        if fibex.is_empty() {
            return arxml::parse_all(entries);
        }
        if fibex.len() != entries.len() {
            return Err(
                "A FIBEX XML file and an ARXML file describe separate inputs; import them in separate steps."
                    .into(),
            );
        }
        if entries.len() > 1 {
            return Err("Import one FIBEX XML file at a time.".into());
        }
        return crate::fibex_import::parse_text(&entries[0].0, &entries[0].1);
    }
    if entries.len() > 1 {
        return Err("Import one DBC file at a time; one DBC is one CAN network.".into());
    }
    crate::dbc_import::parse_text(&entries[0].0, &entries[0].1)
}

pub fn is_dbc_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("dbc"))
}

fn is_fibex_path(path: &Path) -> bool {
    if path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("fibex"))
    {
        return true;
    }
    if !path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("xml"))
    {
        return false;
    }
    std::fs::read_to_string(path)
        .ok()
        .is_some_and(|text| crate::fibex_import::is_fibex_text(&text))
}

fn looks_like_dbc(name: &str, text: &str) -> bool {
    if is_dbc_path(Path::new(name)) {
        return true;
    }
    let text = text.trim_start_matches('\u{feff}').trim_start();
    !text.starts_with('<')
        && text
            .lines()
            .any(|line| line.trim_start().starts_with("BO_ "))
}
