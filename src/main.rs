//! Roxy ARXML — browse a communication matrix, generate the software interface
//! model, validate it, and export ARXML for System Composer.
//!
//! The Rust side owns the matrix, the generator, the writers and the native
//! canvat workbench. The CLI modes below stay available for CI and regression
//! checks.

#![allow(dead_code)]

mod append;
mod arxml;
mod autosave;
mod bridge;
mod dbc_export;
mod dbc_import;
#[cfg(test)]
mod dbc_import_tests;
mod domain_export;
mod export;
#[cfg(test)]
mod export_tests;
mod fibex_export;
mod fibex_import;
mod import;
#[cfg(test)]
mod import_tests;
mod matrix;
mod matrix_write;
#[cfg(test)]
mod matrix_write_tests;
mod mock;
mod model;
mod native;
mod project;
#[cfg(test)]
mod schema_tests;
mod scope;
#[cfg(test)]
mod semantic_tests;
mod snapshot;
mod supplier_add;
#[cfg(test)]
mod supplier_add_tests;
mod supplier_diff;
mod supplier_merge;
mod system_export;

use std::io::Write as _;

fn main() {
    // Windows has no SIGPIPE; a closed pipe must not print a backtrace.
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(text) = info.payload().downcast_ref::<String>()
            && text.contains("failed printing to stdout")
        {
            return;
        }
        default(info);
    }));

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--selfcheck") {
        std::process::exit(selfcheck());
    }
    if let Some(index) = args.iter().position(|arg| arg == "--import") {
        let files: Vec<String> = args[index + 1..].to_vec();
        if files.is_empty() {
            eprintln!(
                "--import needs matrix files (ARXML/DBC/FIBEX XML), or - to read one from stdin"
            );
            std::process::exit(2);
        }
        std::process::exit(import_check(&files));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--export-arxml") {
        let Some(out) = args.get(index + 1) else {
            eprintln!("--export-arxml needs <out.arxml>, then the matrix files");
            std::process::exit(2);
        };
        let files: Vec<String> = args[index + 2..].to_vec();
        if files.is_empty() {
            eprintln!("--export-arxml needs at least one matrix file");
            std::process::exit(2);
        }
        std::process::exit(export_check(std::path::Path::new(out), &files));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--export-dbc") {
        let Some(out) = args.get(index + 1) else {
            eprintln!("--export-dbc needs <out.dbc>, then [--network <name>] and the matrix files");
            std::process::exit(2);
        };
        let mut network: Option<String> = None;
        let mut files = vec![];
        let mut cursor = index + 2;
        while cursor < args.len() {
            if args[cursor] == "--network" {
                network = args.get(cursor + 1).cloned();
                cursor += 2;
            } else {
                files.push(args[cursor].clone());
                cursor += 1;
            }
        }
        if files.is_empty() {
            eprintln!("--export-dbc needs at least one matrix file");
            std::process::exit(2);
        }
        std::process::exit(export_dbc_check(
            std::path::Path::new(out),
            &files,
            network.as_deref(),
        ));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--write-matrix") {
        let Some(out) = args.get(index + 1) else {
            eprintln!("--write-matrix needs <out.arxml>, then the matrix files");
            std::process::exit(2);
        };
        let files = &args[index + 2..];
        if files.is_empty() {
            eprintln!("--write-matrix needs at least one matrix file");
            std::process::exit(2);
        }
        std::process::exit(write_matrix_check(std::path::Path::new(out), files));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--write-sample-matrix") {
        let Some(out) = args.get(index + 1) else {
            eprintln!("--write-sample-matrix needs <out.arxml>");
            std::process::exit(2);
        };
        std::process::exit(write_sample_matrix(std::path::Path::new(out)));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--export-sample") {
        let Some(out) = args.get(index + 1) else {
            eprintln!("--export-sample needs <out.arxml>");
            std::process::exit(2);
        };
        std::process::exit(sample_export(std::path::Path::new(out)));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--write-sample-domains") {
        let Some(out) = args.get(index + 1) else {
            eprintln!("--write-sample-domains needs <out.arxml>");
            std::process::exit(2);
        };
        std::process::exit(write_sample_domains(std::path::Path::new(out)));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--export-domains") {
        let Some(out) = args.get(index + 1) else {
            eprintln!("--export-domains needs <out.arxml>, then the broker/dictionary ARXML files");
            std::process::exit(2);
        };
        let files = &args[index + 2..];
        if files.is_empty() {
            eprintln!("--export-domains needs at least one ARXML file");
            std::process::exit(2);
        }
        std::process::exit(export_domains_check(std::path::Path::new(out), files));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--write-sample-system") {
        let Some(out) = args.get(index + 1) else {
            eprintln!("--write-sample-system needs <out.arxml>");
            std::process::exit(2);
        };
        std::process::exit(write_sample_system(std::path::Path::new(out)));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--export-system") {
        let Some(out) = args.get(index + 1) else {
            eprintln!("--export-system needs <out.arxml>, then the matrix/dictionary ARXML files");
            std::process::exit(2);
        };
        let files = &args[index + 2..];
        if files.is_empty() {
            eprintln!("--export-system needs at least one ARXML file");
            std::process::exit(2);
        }
        std::process::exit(export_system_check(std::path::Path::new(out), files));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--export-ecu-system") {
        let Some(out) = args.get(index + 1) else {
            eprintln!(
                "--export-ecu-system needs <out.arxml> --ecu <name> <matrix/dictionary ARXML files>"
            );
            std::process::exit(2);
        };
        let ecu = parse_bridge_option(&args[index + 2..], "--ecu");
        let files: Vec<String> = args[index + 2..]
            .iter()
            .enumerate()
            .filter(|(offset, arg)| {
                !arg.starts_with("--") && !(*offset > 0 && args[index + 1 + *offset] == "--ecu")
            })
            .map(|(_, arg)| arg.clone())
            .collect();
        let Some(ecu) = ecu else {
            eprintln!("--export-ecu-system needs --ecu <name>");
            std::process::exit(2);
        };
        if files.is_empty() {
            eprintln!("--export-ecu-system needs at least one ARXML file");
            std::process::exit(2);
        }
        std::process::exit(export_ecu_system_check(
            std::path::Path::new(out),
            &ecu,
            &files,
        ));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--signal-impact") {
        let Some(signal) = args.get(index + 1) else {
            eprintln!("--signal-impact needs <signal-name> <matrix/dictionary ARXML files>");
            std::process::exit(2);
        };
        let files = &args[index + 2..];
        if files.is_empty() {
            eprintln!("--signal-impact needs at least one ARXML file");
            std::process::exit(2);
        }
        std::process::exit(signal_impact_check(signal, files));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--autosave-recover") {
        let Some(path) = args.get(index + 1) else {
            eprintln!("--autosave-recover needs <project.raproj>");
            std::process::exit(2);
        };
        match crate::autosave::recover_to_project(std::path::Path::new(path)) {
            Ok(message) => {
                println!("{message}");
            }
            Err(error) => {
                eprintln!("AUTOSAVE RECOVERY FAILED: {error}");
                std::process::exit(1);
            }
        }
    }
    if let Some(index) = args.iter().position(|arg| arg == "--diff") {
        std::process::exit(diff_cli(&args[index + 1..]));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--prebuild") {
        std::process::exit(prebuild_cli(&args[index + 1..]));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--benchmark") {
        std::process::exit(benchmark_cli(&args[index + 1..]));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--system-trace") {
        let Some(mode) = args.get(index + 1) else {
            eprintln!(
                "--system-trace needs <all|ecu|component|simulink> <query> <matrix/dictionary ARXML files>"
            );
            std::process::exit(2);
        };
        let Some(query) = args.get(index + 2) else {
            eprintln!(
                "--system-trace needs <all|ecu|component|simulink> <query> <matrix/dictionary ARXML files>"
            );
            std::process::exit(2);
        };
        let files = &args[index + 3..];
        if files.is_empty() {
            eprintln!("--system-trace needs at least one ARXML file");
            std::process::exit(2);
        }
        std::process::exit(system_trace_check(mode, query, files));
    }
    if args.iter().any(|arg| arg == "--matlab-probe") {
        std::process::exit(matlab_probe_cli());
    }
    if let Some(index) = args.iter().position(|arg| arg == "--matlab-import") {
        std::process::exit(matlab_import_cli(&args[index + 1..]));
    }
    if let Some(index) = args
        .iter()
        .position(|arg| arg == "--matlab-import-composition")
    {
        std::process::exit(matlab_import_composition_cli(&args[index + 1..]));
    }
    if let Some(index) = args
        .iter()
        .position(|arg| arg == "--matlab-update-properties")
    {
        std::process::exit(matlab_update_properties_cli(&args[index + 1..]));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--matlab-read") {
        std::process::exit(matlab_read_cli(&args[index + 1..]));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--matlab-preview") {
        std::process::exit(matlab_preview_cli(&args[index + 1..]));
    }
    if let Some(index) = args.iter().position(|arg| arg == "--matlab-apply") {
        std::process::exit(matlab_apply_cli(&args[index + 1..]));
    }
    if let Err(error) = native::run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn bridge_workspace() -> std::path::PathBuf {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    std::env::temp_dir()
        .join("roxy-arxml-bridge")
        .join(format!("run-{}-{millis}", std::process::id()))
}

fn parse_bridge_option(args: &[String], name: &str) -> Option<String> {
    args.windows(2)
        .find(|window| window[0] == name)
        .map(|window| window[1].clone())
}

fn print_bridge_run(run: &bridge::runner::BridgeRun, extra: Option<serde_json::Value>) -> i32 {
    let mut value = serde_json::json!({ "response": &run.response });
    if let Some(extra) = extra {
        value["preview"] = extra;
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".into())
    );
    match run.response.status {
        bridge::protocol::BridgeStatus::Ok | bridge::protocol::BridgeStatus::NeedsReview => 0,
        _ => 1,
    }
}

fn matlab_probe_cli() -> i32 {
    let runner = bridge::runner::BridgeRunner::new();
    let run = runner.probe_environment(&bridge_workspace());
    print_bridge_run(&run, None)
}

fn matlab_import_cli(args: &[String]) -> i32 {
    let component = parse_bridge_option(args, "--component");
    let positional: Vec<&String> = args
        .iter()
        .enumerate()
        .filter(|(index, arg)| {
            !arg.starts_with("--") && !(*index > 0 && args[*index - 1] == "--component")
        })
        .map(|(_, arg)| arg)
        .collect();
    if positional.len() < 2 {
        eprintln!("--matlab-import needs <arxml> <model.slx> [--component <path>]");
        return 2;
    }
    let runner = bridge::runner::BridgeRunner::new();
    let run = runner.import_component(
        &bridge_workspace(),
        std::path::Path::new(positional[0]),
        std::path::Path::new(positional[1]),
        component.as_deref(),
    );
    print_bridge_run(&run, None)
}

fn resolve_composition_path(arxml: &str, model_stem: Option<&str>) -> Result<String, String> {
    let imported = crate::import::parse_files(&[std::path::PathBuf::from(arxml)])?;
    let compositions = &imported.domains.software.compositions;
    if compositions.is_empty() {
        return Err(format!(
            "No COMPOSITION-SW-COMPONENT-TYPE was found in {arxml}."
        ));
    }
    let selected = model_stem
        .and_then(|stem| {
            compositions
                .iter()
                .find(|composition| composition.name.eq_ignore_ascii_case(stem))
        })
        .or_else(|| (compositions.len() == 1).then(|| &compositions[0]))
        .ok_or_else(|| {
            format!(
                "The ARXML file contains multiple compositions ({}); specify --composition.",
                compositions
                    .iter()
                    .map(|composition| composition.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;
    Ok(format!(
        "{}/{}",
        selected.package.trim_end_matches('/'),
        selected.name
    ))
}

fn matlab_import_composition_cli(args: &[String]) -> i32 {
    let composition = parse_bridge_option(args, "--composition");
    let positional: Vec<&String> = args
        .iter()
        .enumerate()
        .filter(|(index, arg)| {
            !arg.starts_with("--") && !(*index > 0 && args[*index - 1] == "--composition")
        })
        .map(|(_, arg)| arg)
        .collect();
    if positional.len() < 2 {
        eprintln!(
            "--matlab-import-composition needs <system.arxml> <composition.slx> [--composition <path>]"
        );
        return 2;
    }
    let arxml = positional[0];
    let model = positional[1];
    let stem = std::path::Path::new(model)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned());
    let composition = match composition {
        Some(value) => value,
        None => match resolve_composition_path(arxml, stem.as_deref()) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("Could not resolve composition: {error}");
                return 2;
            }
        },
    };
    let runner = bridge::runner::BridgeRunner::new();
    let run = runner.import_composition(
        &bridge_workspace(),
        std::path::Path::new(arxml),
        std::path::Path::new(model),
        &composition,
    );
    print_bridge_run(&run, None)
}

fn matlab_update_properties_cli(args: &[String]) -> i32 {
    let backup = parse_bridge_option(args, "--backup");
    let root = parse_bridge_option(args, "--root");
    let category = parse_bridge_option(args, "--category");
    let package = parse_bridge_option(args, "--package");
    let value_options = ["--backup", "--root", "--category", "--package"];
    let positional: Vec<&String> = args
        .iter()
        .enumerate()
        .filter(|(index, arg)| {
            !arg.starts_with("--")
                && !(*index > 0 && value_options.contains(&args[*index - 1].as_str()))
        })
        .map(|(_, arg)| arg)
        .collect();
    if positional.len() < 2 {
        eprintln!(
            "--matlab-update-properties needs <arxml> <model.slx> [--backup <backup.slx>] [--root <path>] [--category <category>] [--package <package>]"
        );
        return 2;
    }
    let model_path = std::path::Path::new(positional[1]);
    let backup_path = backup
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| bridge::runner::default_backup_path(model_path));
    let runner = bridge::runner::BridgeRunner::new();
    let run = runner.update_properties(
        &bridge_workspace(),
        std::path::Path::new(positional[0]),
        model_path,
        &backup_path,
        root.as_deref(),
        category.as_deref(),
        package.as_deref(),
    );
    print_bridge_run(&run, None)
}

fn matlab_read_cli(args: &[String]) -> i32 {
    let Some(model) = args.first().filter(|arg| !arg.starts_with("--")) else {
        eprintln!("--matlab-read needs <model.slx>");
        return 2;
    };
    let runner = bridge::runner::BridgeRunner::new();
    let run = runner.read_model(&bridge_workspace(), std::path::Path::new(model));
    print_bridge_run(&run, None)
}

fn matlab_preview_cli(args: &[String]) -> i32 {
    let component = parse_bridge_option(args, "--component");
    let positional: Vec<&String> = args
        .iter()
        .enumerate()
        .filter(|(index, arg)| {
            !arg.starts_with("--") && !(*index > 0 && args[*index - 1] == "--component")
        })
        .map(|(_, arg)| arg)
        .collect();
    if positional.len() < 2 {
        eprintln!("--matlab-preview needs <arxml> <model.slx> [--component <path>]");
        return 2;
    }
    let arxml = std::path::Path::new(positional[0]);
    let runner = bridge::runner::BridgeRunner::new();
    let run = runner.preview_update(
        &bridge_workspace(),
        arxml,
        std::path::Path::new(positional[1]),
        component.as_deref(),
    );
    let extra = match bridge::sync::preview_from_response(arxml, &run.response) {
        Ok(summary) => Some(serde_json::to_value(&summary).unwrap_or(serde_json::Value::Null)),
        Err(error) => {
            eprintln!("preview comparison failed: {error}");
            None
        }
    };
    print_bridge_run(&run, extra)
}

fn matlab_apply_cli(args: &[String]) -> i32 {
    let component = parse_bridge_option(args, "--component");
    let token = parse_bridge_option(args, "--token");
    let backup = parse_bridge_option(args, "--backup");
    let select = parse_bridge_option(args, "--select");
    let keep_model = parse_bridge_option(args, "--keep-model");
    let selective = select.is_some() || keep_model.is_some();
    let value_options = [
        "--component",
        "--token",
        "--backup",
        "--select",
        "--keep-model",
    ];
    let positional: Vec<&String> = args
        .iter()
        .enumerate()
        .filter(|(index, arg)| {
            !arg.starts_with("--")
                && !(*index > 0 && value_options.contains(&args[*index - 1].as_str()))
        })
        .map(|(_, arg)| arg)
        .collect();
    if positional.len() < 2 || (token.is_none() && !selective) {
        eprintln!(
            "--matlab-apply needs <arxml> <model.slx> --token <preview-token> [--backup <backup.slx>] [--component <path>] [--select <id,id|all>] [--keep-model <id,id>]"
        );
        return 2;
    }
    let arxml_path = std::path::Path::new(positional[0]);
    let model_path = std::path::Path::new(positional[1]);
    let backup_path = backup
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| bridge::runner::default_backup_path(model_path));
    let runner = bridge::runner::BridgeRunner::new();
    let workspace = bridge_workspace();
    let mut token_value = token.clone();
    let mut effective_arxml: Option<std::path::PathBuf> = None;
    let mut extra = None;
    if selective {
        let preview_run =
            runner.preview_update(&workspace, arxml_path, model_path, component.as_deref());
        let summary = match bridge::sync::preview_from_response(arxml_path, &preview_run.response) {
            Ok(summary) => summary,
            Err(error) => {
                eprintln!("selective preview failed: {error}");
                return 1;
            }
        };
        if let Some(expected) = &token
            && expected != &summary.preview_token
        {
            eprintln!(
                "preview token does not match the current ARXML/model state; refresh the preview first"
            );
            return 1;
        }
        token_value = Some(summary.preview_token.clone());
        let known: std::collections::BTreeSet<&str> = summary
            .changes
            .iter()
            .map(|change| change.id.as_str())
            .collect();
        let mut selected = std::collections::BTreeSet::new();
        if let Some(list) = &select {
            for part in list
                .split([',', ';', ' ', '，', '；'])
                .map(str::trim)
                .filter(|part| !part.is_empty())
            {
                if part == "all" {
                    selected.extend(summary.changes.iter().map(|change| change.id.clone()));
                } else if known.contains(part) {
                    selected.insert(part.to_string());
                } else {
                    eprintln!("unknown change id in --select: {part}");
                    return 1;
                }
            }
        }
        if let Some(list) = &keep_model {
            for part in list
                .split([',', ';', ' ', '，', '；'])
                .map(str::trim)
                .filter(|part| !part.is_empty())
            {
                if known.contains(part) {
                    selected.remove(part);
                } else {
                    eprintln!("unknown change id in --keep-model: {part}");
                    return 1;
                }
            }
        }
        let merged =
            match bridge::sync::selective_arxml(arxml_path, &summary.model_state, &selected) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("selective ARXML generation failed: {error}");
                    return 1;
                }
            };
        let merged_path = workspace.join("selective-effective.arxml");
        if let Err(error) = std::fs::write(&merged_path, merged) {
            eprintln!("could not write {}: {error}", merged_path.display());
            return 1;
        }
        effective_arxml = Some(merged_path);
        let skipped: Vec<&str> = summary
            .changes
            .iter()
            .filter(|change| !selected.contains(&change.id))
            .map(|change| change.id.as_str())
            .collect();
        extra = Some(serde_json::json!({
            "selective": true,
            "selected": selected.iter().collect::<Vec<_>>(),
            "kept_model": skipped,
            "conflicts_kept": summary
                .changes
                .iter()
                .filter(|change| change.conflict && !selected.contains(&change.id))
                .count(),
        }));
    }
    let run = runner.apply_update_with_effective(
        &workspace,
        arxml_path,
        effective_arxml.as_deref(),
        model_path,
        token_value.as_deref().unwrap_or_default(),
        &backup_path,
        component.as_deref(),
    );
    print_bridge_run(&run, extra)
}

/// Read the given files into (name, text) pairs; `-` reads stdin.
fn read_entries(files: &[String]) -> Result<Vec<(String, String)>, String> {
    let mut entries = Vec::with_capacity(files.len());
    for file in files {
        if file == "-" {
            use std::io::Read as _;
            let mut bytes = Vec::new();
            std::io::stdin()
                .read_to_end(&mut bytes)
                .map_err(|error| format!("Could not read stdin: {error}"))?;
            let text = match String::from_utf8(bytes) {
                Ok(text) => text,
                Err(error) => {
                    let bytes = error.into_bytes();
                    crate::dbc_import::decode(&bytes, "stdin")?.0.into_owned()
                }
            };
            entries.push(("stdin.arxml".to_string(), text));
            continue;
        }
        let path = std::path::Path::new(file);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| file.clone());
        let bytes =
            std::fs::read(path).map_err(|error| format!("Could not read {name}: {error}"))?;
        let text = if crate::import::is_dbc_path(path) {
            crate::dbc_import::decode(&bytes, &name)?.0.into_owned()
        } else {
            String::from_utf8(bytes)
                .map_err(|_| format!("Could not read {name}: the file is not UTF-8."))?
        };
        entries.push((name, text));
    }
    Ok(entries)
}

/// Headless export: read a matrix, generate, plan every ECU, write the ARXML and
/// check that every reference inside the written file resolves.
fn export_check(out_path: &std::path::Path, files: &[String]) -> i32 {
    let out = std::io::stdout();
    let mut out = out.lock();
    let entries = match read_entries(files) {
        Ok(entries) => entries,
        Err(error) => {
            let _ = writeln!(out, "IMPORT FAILED: {error}");
            return 1;
        }
    };
    let import = match crate::import::parse_entries(&entries) {
        Ok(import) => import,
        Err(error) => {
            let _ = writeln!(out, "IMPORT FAILED: {error}");
            return 1;
        }
    };
    let mut project = model::Project::default();
    project.name = import
        .files
        .first()
        .map(|file| file.trim_end_matches(".arxml").to_string())
        .unwrap_or_else(|| "export".into());
    project.source_file = Some(import.files.join(" + "));
    project.source_paths = files.iter().map(std::path::PathBuf::from).collect();
    project.source_stamps = import.stamps.clone();
    project.provenance = import.provenance;
    project.mock = false;
    project.comm = import.comm;
    project.diagnostics = import.diagnostics;
    write_export(&mut project, out_path)
}

/// Headless DBC write: read a matrix and write one CAN/CAN FD network.
fn export_dbc_check(out_path: &std::path::Path, files: &[String], network: Option<&str>) -> i32 {
    let entries = match read_entries(files) {
        Ok(entries) => entries,
        Err(error) => {
            println!("READ FAILED: {error}");
            return 1;
        }
    };
    let import = match crate::import::parse_entries(&entries) {
        Ok(import) => import,
        Err(error) => {
            println!("READ FAILED: {error}");
            return 1;
        }
    };
    let mut project = model::Project::default();
    project.name = import
        .files
        .first()
        .map(|file| file.trim_end_matches(".arxml").to_string())
        .unwrap_or_else(|| "matrix".into());
    project.source_file = Some(import.files.join(" + "));
    project.source_paths = files.iter().map(std::path::PathBuf::from).collect();
    project.source_stamps = import.stamps.clone();
    project.provenance = import.provenance;
    project.mock = false;
    project.comm = import.comm;
    project.diagnostics = import.diagnostics;

    let can_networks: Vec<&model::Network> = project
        .comm
        .networks
        .iter()
        .filter(|network| network.medium.eq_ignore_ascii_case("CAN"))
        .collect();
    let chosen = match network {
        Some(name) => can_networks
            .iter()
            .find(|candidate| candidate.name.eq_ignore_ascii_case(name))
            .copied(),
        None if can_networks.len() == 1 => can_networks.first().copied(),
        None => {
            let names = can_networks
                .iter()
                .map(|network| network.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            if names.is_empty() {
                println!("No CAN network in the matrix.");
            } else {
                println!(
                    "The matrix has multiple CAN networks ({names}); choose one with --network <name>."
                );
            }
            return 2;
        }
    };
    let Some(chosen) = chosen else {
        println!(
            "No CAN network named {}; available: {}",
            network.unwrap_or(""),
            can_networks
                .iter()
                .map(|network| network.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        return 2;
    };
    let (text, report) = dbc_export::dbc(&project, Some(chosen.id));
    println!("{}", report.headline());
    for line in &report.lines {
        println!(
            "  {} {}: {} — {}",
            line.kind.label(),
            line.code,
            line.subject,
            line.reason
        );
    }
    if text.is_empty() || report.blocked() {
        return 1;
    }
    if let Err(error) = std::fs::write(out_path, text) {
        println!("Could not write {}: {error}", out_path.display());
        return 1;
    }
    println!("Wrote {}", out_path.display());
    0
}

/// Headless matrix write: read a matrix, write the in-memory model as a new
/// System Description, then read the written file back and report both sides.
fn write_matrix_check(out_path: &std::path::Path, files: &[String]) -> i32 {
    let entries = match read_entries(files) {
        Ok(entries) => entries,
        Err(error) => {
            println!("READ FAILED: {error}");
            return 1;
        }
    };
    let import = match crate::import::parse_entries(&entries) {
        Ok(import) => import,
        Err(error) => {
            println!("READ FAILED: {error}");
            return 1;
        }
    };
    let mut project = model::Project::default();
    project.name = files
        .first()
        .map(|file| {
            std::path::Path::new(file)
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| "matrix".into())
        })
        .unwrap_or_else(|| "matrix".into());
    project.source_file = Some(import.files.join(" + "));
    project.source_paths = files.iter().map(std::path::PathBuf::from).collect();
    project.source_stamps = import.stamps.clone();
    project.provenance = import.provenance;
    project.mock = false;
    project.comm = import.comm;
    project.diagnostics = import.diagnostics;

    let (text, report) = matrix_write::arxml(&project);
    println!("{}", report.headline());
    for line in &report.lines {
        println!(
            "  {} {}: {} — {}",
            line.kind.label(),
            line.code,
            line.subject,
            line.reason
        );
    }
    if text.is_empty() {
        println!("NOT WRITTEN");
        return 1;
    }
    if let Err(error) = std::fs::write(out_path, &text) {
        println!("Could not write {}: {error}", out_path.display());
        return 1;
    }
    let problems = export::check_references(&text);
    println!(
        "wrote {} bytes to {}; unresolved references: {}",
        text.len(),
        out_path.display(),
        problems.len()
    );
    for problem in &problems {
        println!("  {problem}");
    }
    match arxml::parse_all(&[("written_matrix.arxml".to_string(), text)]) {
        Ok(back) => {
            let errors = back
                .diagnostics
                .iter()
                .filter(|entry| entry.severity == model::Severity::Error)
                .count();
            let warnings = back
                .diagnostics
                .iter()
                .filter(|entry| entry.severity == model::Severity::Warning)
                .count();
            println!(
                "read back: {} signals · {} pdus · {} frames · {} ecus · {} networks · {errors} errors / {warnings} warnings",
                back.comm.signals.len(),
                back.comm.pdus.len(),
                back.comm.frames.len(),
                back.comm.ecus.len(),
                back.comm.networks.len()
            );
            if problems.is_empty() && errors == 0 {
                0
            } else {
                1
            }
        }
        Err(error) => {
            println!("READ BACK FAILED: {error}");
            1
        }
    }
}

/// Write the built-in sample matrix as a file, for the same out-of-window check.
fn write_sample_matrix(out_path: &std::path::Path) -> i32 {
    let project = mock::sample(Some("VehiclePlatform_Communication.arxml".into()));
    let (text, report) = matrix_write::arxml(&project);
    println!("{}", report.headline());
    if text.is_empty() {
        println!("NOT WRITTEN");
        return 1;
    }
    if let Err(error) = std::fs::write(out_path, &text) {
        println!("Could not write {}: {error}", out_path.display());
        return 1;
    }
    let problems = export::check_references(&text);
    println!(
        "wrote {} bytes to {}; unresolved references: {}",
        text.len(),
        out_path.display(),
        problems.len()
    );
    if problems.is_empty() { 0 } else { 1 }
}

fn write_sample_domains(out_path: &std::path::Path) -> i32 {
    let project = crate::domain_export::sample_domain_project(model::SchemaVersion::R21_11);
    let (text, report) = crate::domain_export::arxml(&project);
    println!("{}", report.headline());
    if text.is_empty() {
        println!("NOT WRITTEN");
        return 1;
    }
    if let Err(error) = std::fs::write(out_path, &text) {
        println!("Could not write {}: {error}", out_path.display());
        return 1;
    }
    let problems = export::check_references(&text);
    println!(
        "wrote {} bytes to {}; unresolved references: {}",
        text.len(),
        out_path.display(),
        problems.len()
    );
    if problems.is_empty() { 0 } else { 1 }
}

fn project_from_files(files: &[String]) -> Result<model::Project, String> {
    let entries = read_entries(files)?;
    let import = crate::import::parse_entries(&entries)?;
    let mut project = model::Project::default();
    project.name = files
        .first()
        .and_then(|file| {
            std::path::Path::new(file)
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "system".into());
    project.comm = import.comm;
    project.domains = import.domains;
    project.schema = if import.schema.contains("00052") {
        model::SchemaVersion::R23_11
    } else if import.schema.contains("00044") {
        model::SchemaVersion::R4_3_1
    } else {
        model::SchemaVersion::R21_11
    };
    Ok(project)
}

fn write_sample_system(out_path: &std::path::Path) -> i32 {
    let project = crate::domain_export::sample_system_project(model::SchemaVersion::R21_11);
    let (text, report) = crate::system_export::arxml(&project);
    println!("{}", report.headline());
    for line in &report.lines {
        if line.kind != model::ReportKind::Note {
            println!(
                "  {} {}: {} — {}",
                line.kind.label(),
                line.code,
                line.subject,
                line.reason
            );
        }
    }
    if text.is_empty() {
        return 1;
    }
    match std::fs::write(out_path, &text) {
        Ok(()) => {
            println!("wrote {} bytes to {}", text.len(), out_path.display());
            0
        }
        Err(error) => {
            println!("Could not write {}: {error}", out_path.display());
            1
        }
    }
}

fn export_system_check(out_path: &std::path::Path, files: &[String]) -> i32 {
    let project = match project_from_files(files) {
        Ok(project) => project,
        Err(error) => {
            println!("IMPORT FAILED: {error}");
            return 1;
        }
    };
    let (text, report) = crate::system_export::arxml(&project);
    println!("{}", report.headline());
    for line in report
        .lines
        .iter()
        .filter(|line| line.kind != model::ReportKind::Note)
    {
        println!(
            "  {} {}: {} — {}",
            line.kind.label(),
            line.code,
            line.subject,
            line.reason
        );
    }
    if text.is_empty() {
        return 1;
    }
    match std::fs::write(out_path, &text) {
        Ok(()) => {
            println!("wrote {} bytes to {}", text.len(), out_path.display());
            0
        }
        Err(error) => {
            println!("Could not write {}: {error}", out_path.display());
            1
        }
    }
}

fn export_ecu_system_check(out_path: &std::path::Path, ecu_name: &str, files: &[String]) -> i32 {
    let project = match project_from_files(files) {
        Ok(project) => project,
        Err(error) => {
            println!("IMPORT FAILED: {error}");
            return 1;
        }
    };
    let Some(ecu) = project
        .comm
        .ecus
        .iter()
        .find(|ecu| ecu.name.eq_ignore_ascii_case(ecu_name))
    else {
        println!("ECU {ecu_name} is not in the imported project.");
        return 1;
    };
    let (text, report) = crate::system_export::ecu_extract(&project, ecu.id);
    println!("{}", report.headline());
    for line in report.lines.iter().filter(|line| {
        !matches!(
            line.kind,
            model::ReportKind::Note | model::ReportKind::Created
        )
    }) {
        println!(
            "  {} {}: {} — {}",
            line.kind.label(),
            line.code,
            line.subject,
            line.reason
        );
    }
    if text.is_empty() {
        return 1;
    }
    match std::fs::write(out_path, &text) {
        Ok(()) => {
            println!("wrote {} bytes to {}", text.len(), out_path.display());
            0
        }
        Err(error) => {
            println!("Could not write {}: {error}", out_path.display());
            1
        }
    }
}

fn signal_impact_check(signal_name: &str, files: &[String]) -> i32 {
    let project = match project_from_files(files) {
        Ok(project) => project,
        Err(error) => {
            println!("IMPORT FAILED: {error}");
            return 1;
        }
    };
    let Some(signal) = project
        .comm
        .system_signals
        .iter()
        .find(|signal| signal.name.eq_ignore_ascii_case(signal_name))
    else {
        println!("System signal {signal_name} is not in the imported project.");
        return 1;
    };
    let impact = crate::model::mapping::signal_impact(&project, signal.id);
    println!(
        "{}",
        serde_json::to_string_pretty(&impact).unwrap_or_else(|_| "{}".into())
    );
    0
}

fn project_from_input_files(files: &[String]) -> Result<model::Project, String> {
    if files.len() == 1 && crate::project::is_project_path(std::path::Path::new(&files[0])) {
        crate::project::load(std::path::Path::new(&files[0]))
    } else {
        project_from_files(files)
    }
}

fn diff_cli(args: &[String]) -> i32 {
    let mut format = "text";
    let mut files = vec![];
    for arg in args {
        match arg.as_str() {
            "--json" => format = "json",
            "--csv" => format = "csv",
            value if value.starts_with("--") => {
                eprintln!("Unknown --diff option: {value}");
                return 2;
            }
            value => files.push(value.to_string()),
        }
    }
    if files.len() != 2 {
        eprintln!("--diff needs <before.raproj|arxml> <after.raproj|arxml> [--json|--csv]");
        return 2;
    }
    let before = match project_from_input_files(&files[..1]) {
        Ok(project) => project,
        Err(error) => {
            eprintln!("DIFF BEFORE FAILED: {error}");
            return 1;
        }
    };
    let after = match project_from_input_files(&files[1..2]) {
        Ok(project) => project,
        Err(error) => {
            eprintln!("DIFF AFTER FAILED: {error}");
            return 1;
        }
    };
    let diff = model::diff::diff_projects(&before, &after);
    let content = match format {
        "json" => serde_json::to_string_pretty(&diff).unwrap_or_else(|_| "{}".into()),
        "csv" => diff.to_csv(),
        _ => {
            let mut text = format!("{}\n", diff.headline());
            for entry in &diff.entries {
                text.push_str(&format!(
                    "  {:<8} [{}/{}] {} — {}\n",
                    entry.status.label(),
                    entry.area,
                    entry.kind,
                    entry.name,
                    entry.details.join("; ")
                ));
            }
            text
        }
    };
    print!("{content}");
    0
}

fn prebuild_cli(args: &[String]) -> i32 {
    let mut format = "text";
    let mut out: Option<String> = None;
    let mut files = vec![];
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => format = "json",
            "--csv" => format = "csv",
            "--out" => {
                out = args.get(index + 1).cloned();
                index += 1;
            }
            value => files.push(value.to_string()),
        }
        index += 1;
    }
    if files.is_empty() {
        eprintln!("--prebuild needs ARXML files or one .raproj [--json|--csv] [--out <file>]");
        return 2;
    }
    let project = match project_from_input_files(&files) {
        Ok(project) => project,
        Err(error) => {
            eprintln!("PRE-BUILD INPUT FAILED: {error}");
            return 1;
        }
    };
    let report = model::pre_build::pre_build_validation(&project);
    let content = match format {
        "json" => serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".into()),
        "csv" => report.to_csv(),
        _ => {
            let mut text = format!("{}\n", report.headline());
            for check in report.checks.iter().filter(|check| check.status != "pass") {
                text.push_str(&format!(
                    "  check {:<16} {} ({} diagnostics)\n",
                    check.name, check.status, check.diagnostics
                ));
            }
            for diagnostic in &report.diagnostics {
                text.push_str(&format!(
                    "  {:<11} {:<8} [{}] {} — {}",
                    diagnostic.severity.label(),
                    diagnostic.code,
                    diagnostic.category,
                    diagnostic.object.as_deref().unwrap_or("—"),
                    diagnostic.message
                ));
                if let Some(suggestion) = &diagnostic.suggestion {
                    text.push_str(&format!(" (Suggestion: {suggestion})"));
                }
                text.push('\n');
            }
            text
        }
    };
    match out {
        Some(path) => {
            if let Err(error) = std::fs::write(&path, &content) {
                eprintln!("Could not write {path}: {error}");
                return 1;
            }
            println!("{}", report.headline());
        }
        None => print!("{content}"),
    }
    report.exit_code()
}

fn benchmark_cli(files: &[String]) -> i32 {
    if files.is_empty() {
        eprintln!("--benchmark needs ARXML files or one .raproj");
        return 2;
    }
    let started = std::time::Instant::now();
    let project = match project_from_input_files(files) {
        Ok(project) => project,
        Err(error) => {
            eprintln!("BENCHMARK INPUT FAILED: {error}");
            return 1;
        }
    };
    let import_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = std::time::Instant::now();
    let report = model::pre_build::pre_build_validation(&project);
    let prebuild_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = std::time::Instant::now();
    let (system_text, system_report) = crate::system_export::arxml(&project);
    let system_export_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = std::time::Instant::now();
    let trace = model::system_trace::cross_layer_trace(&project);
    let trace_ms = started.elapsed().as_secs_f64() * 1000.0;
    let value = serde_json::json!({
        "import_ms": import_ms,
        "prebuild_ms": prebuild_ms,
        "system_export_ms": system_export_ms,
        "trace_ms": trace_ms,
        "signals": project.comm.signals.len(),
        "components": project.domains.software.components.len(),
        "runnables": project.domains.behavior.runnables.len(),
        "prebuild_diagnostics": report.diagnostics.len(),
        "system_export_bytes": system_text.len(),
        "system_export_blocked": system_report.blocked(),
        "trace_rows": trace.len(),
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".into())
    );
    0
}

fn system_trace_check(mode: &str, query: &str, files: &[String]) -> i32 {
    let project = match project_from_files(files) {
        Ok(project) => project,
        Err(error) => {
            println!("IMPORT FAILED: {error}");
            return 1;
        }
    };
    let rows = match mode {
        "all" => crate::model::system_trace::cross_layer_trace(&project),
        "ecu" => crate::model::system_trace::trace_for_ecu(&project, query),
        "simulink" => crate::model::system_trace::trace_for_simulink(&project, query),
        "component" => {
            let Some(component) = project
                .domains
                .software
                .components
                .iter()
                .find(|component| component.name.eq_ignore_ascii_case(query))
            else {
                println!("Software component {query} is not in the imported project.");
                return 1;
            };
            crate::model::system_trace::trace_for_component(&project, component.id)
        }
        "prototype" => {
            let Some(prototype) = project
                .domains
                .software
                .compositions
                .iter()
                .flat_map(|composition| composition.prototypes.iter())
                .find(|prototype| prototype.name.eq_ignore_ascii_case(query))
            else {
                println!("Prototype {query} is not in the imported project.");
                return 1;
            };
            crate::model::system_trace::trace_for_prototype(&project, prototype.id)
        }
        _ => {
            println!("Unknown --system-trace mode {mode}.");
            return 2;
        }
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&rows).unwrap_or_else(|_| "[]".into())
    );
    0
}

/// Generate the tool's own sample and write its export, so a file can be checked
/// against a real importer without opening the window.
fn sample_export(out_path: &std::path::Path) -> i32 {
    let mut project = mock::sample(Some("VehiclePlatform_Communication.arxml".into()));
    write_export(&mut project, out_path)
}

/// Headless data dictionary / SWC export: read ARXML files and write the
/// dictionary and software domain as a checked ARXML document.
fn export_domains_check(out_path: &std::path::Path, files: &[String]) -> i32 {
    let entries = match read_entries(files) {
        Ok(entries) => entries,
        Err(error) => {
            println!("READ FAILED: {error}");
            return 1;
        }
    };
    let import = match crate::import::parse_entries(&entries) {
        Ok(import) => import,
        Err(error) => {
            println!("IMPORT FAILED: {error}");
            return 1;
        }
    };
    let mut project = model::Project::default();
    project.name = files
        .first()
        .and_then(|file| {
            std::path::Path::new(file)
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "domains".into());
    project.comm = import.comm;
    project.domains = import.domains;
    project.schema = if import.schema.contains("00052") {
        model::SchemaVersion::R23_11
    } else if import.schema.contains("00044") {
        model::SchemaVersion::R4_3_1
    } else {
        model::SchemaVersion::R21_11
    };
    match crate::domain_export::write_to(&project, out_path) {
        Ok(report) => {
            println!("{}", report.headline());
            for line in &report.lines {
                if line.kind != model::ReportKind::Created {
                    println!(
                        "  {} {}: {} — {}",
                        line.kind.label(),
                        line.code,
                        line.subject,
                        line.reason
                    );
                }
            }
            if report.blocked() || report.path.is_none() {
                1
            } else {
                0
            }
        }
        Err(error) => {
            println!("{error}");
            1
        }
    }
}

/// Generate, export and write one project, printing what each step reported.
/// Exit 1 while an unresolved reference or a refused write stands.
fn write_export(project: &mut model::Project, out_path: &std::path::Path) -> i32 {
    let report = model::apply_generation(project);
    println!("{}", report.headline());
    let plan = model::plan_export(project);
    let (text, report) = export::arxml(project, &plan);
    println!("{}", report.headline());
    for line in report
        .lines
        .iter()
        .filter(|line| line.kind != model::ReportKind::Created)
    {
        println!(
            "  {} {}: {} — {}",
            line.kind.label(),
            line.code,
            line.subject,
            line.reason
        );
    }
    if text.is_empty() {
        println!("NOT WRITTEN");
        return 1;
    }
    if let Err(error) = std::fs::write(out_path, &text) {
        println!("Could not write {}: {error}", out_path.display());
        return 1;
    }
    let problems = export::check_references(&text);
    println!(
        "wrote {} bytes to {}; unresolved references: {}",
        text.len(),
        out_path.display(),
        problems.len()
    );
    for problem in &problems {
        println!("  {problem}");
    }
    if problems.is_empty() { 0 } else { 1 }
}

/// Headless read of a real communication matrix: what was understood, and every
/// reference or missing attribute that stopped it. Exit 1 while an error stands.
fn import_check(files: &[String]) -> i32 {
    let out = std::io::stdout();
    let mut out = out.lock();
    let entries = match read_entries(files) {
        Ok(entries) => entries,
        Err(error) => {
            let _ = writeln!(out, "IMPORT FAILED: {error}");
            return 1;
        }
    };
    let import = match crate::import::parse_entries(&entries) {
        Ok(import) => import,
        Err(error) => {
            let _ = writeln!(out, "IMPORT FAILED: {error}");
            return 1;
        }
    };
    let counts = import.comm.counts();
    let errors = import
        .diagnostics
        .iter()
        .filter(|d| d.severity == model::Severity::Error)
        .count();
    let warnings = import
        .diagnostics
        .iter()
        .filter(|d| d.severity == model::Severity::Warning)
        .count();
    let _ = writeln!(
        out,
        "signals {} · pdus {} · frames {} · ecus {} · networks {} · objects {} · packages {}",
        counts.signals,
        counts.pdus,
        counts.frames,
        counts.ecus,
        counts.networks,
        import.objects,
        import.packages
    );
    let _ = writeln!(out, "schema: {}", import.schema);
    let _ = writeln!(out, "diagnostics: {errors} errors / {warnings} warnings");
    for diagnostic in &import.diagnostics {
        let _ = writeln!(
            out,
            "  {:?} {}: {}{}",
            diagnostic.severity,
            diagnostic.code,
            diagnostic.message,
            diagnostic
                .arxml_path
                .as_deref()
                .map(|path| format!("  [{path}]"))
                .unwrap_or_default()
        );
    }
    let _ = writeln!(
        out,
        "senderless pdus {} · pdus without a frame {}",
        import
            .comm
            .pdus
            .iter()
            .filter(|pdu| {
                pdu.kind != crate::model::PduKind::Secured
                    && import.comm.pdu_senders(pdu.id).is_empty()
                    && import.comm.contained_mapping(pdu.id).is_none()
                    && import.comm.multiplexed_parent(pdu.id).is_none()
            })
            .count(),
        import
            .comm
            .pdus
            .iter()
            .filter(|pdu| {
                import.comm.contained_mapping(pdu.id).is_none()
                    && import.comm.multiplexed_parent(pdu.id).is_none()
                    && import.comm.carrying_frame(pdu.id).is_none()
            })
            .count()
    );
    if std::env::args().any(|arg| arg == "--generate") {
        let mut project = model::Project::default();
        project.name = "import".into();
        project.source_file = Some(import.files.join(" + "));
        project.provenance = import.provenance.clone();
        project.mock = false;
        project.comm = import.comm;
        let report = model::apply_generation(&mut project);
        let _ = writeln!(out, "{}", report.headline());
        for kind in [
            model::ReportKind::Created,
            model::ReportKind::Kept,
            model::ReportKind::Skipped,
            model::ReportKind::Conflict,
            model::ReportKind::NeedsReview,
            model::ReportKind::Note,
            model::ReportKind::Removed,
            model::ReportKind::Blocked,
        ] {
            let _ = writeln!(out, "  {:<12} {}", kind.label(), report.count(kind));
        }
        for line in report
            .lines
            .iter()
            .filter(|line| line.severity() != model::Severity::Info)
            .take(12)
        {
            let _ = writeln!(
                out,
                "  {} {}: {} — {}",
                line.kind.label(),
                line.code,
                line.subject,
                line.reason
            );
        }
        model::validate(&mut project);
        let (errors, warnings) = project.problem_counts();
        let _ = writeln!(out, "validation: {errors} error(s) / {warnings} warning(s)");
    }
    if errors > 0 {
        return 1;
    }
    0
}

/// Headless smoke path: builds the sample model, generates, validates and plans
/// an export, then prints what happened. Used by tests and CI.
fn selfcheck() -> i32 {
    let mut project = mock::sample(Some("VehiclePlatform_Communication.arxml".into()));
    let report = model::apply_generation(&mut project);
    model::validate(&mut project);
    let plan = model::plan_export(&project);
    let counts = project.counts();
    let (errors, warnings) = project.problem_counts();

    let out = std::io::stdout();
    let mut out = out.lock();
    let _ = writeln!(
        out,
        "signals {} · pdus {} · frames {} · ecus {} · networks {} · groups {}",
        counts.signals, counts.pdus, counts.frames, counts.ecus, counts.networks, counts.groups
    );
    let _ = writeln!(
        out,
        "interfaces {} · data elements {} · data types {}",
        counts.interfaces, counts.elements, counts.types
    );
    let outcomes = |kind: model::ReportKind| report.count(kind);
    let _ = writeln!(
        out,
        "report: {} | created {} changed {} kept {} skipped {} needs review {} conflicts {} removed {}",
        report.headline(),
        outcomes(model::ReportKind::Created),
        outcomes(model::ReportKind::Changed),
        outcomes(model::ReportKind::Kept),
        outcomes(model::ReportKind::Skipped),
        outcomes(model::ReportKind::NeedsReview),
        outcomes(model::ReportKind::Conflict),
        outcomes(model::ReportKind::Removed),
    );
    let level = |severity: model::Severity| {
        report
            .lines
            .iter()
            .filter(|line| line.severity() == severity)
            .count()
    };
    let _ = writeln!(
        out,
        "levels: {} error / {} warning / {} info of {} rows",
        level(model::Severity::Error),
        level(model::Severity::Warning),
        level(model::Severity::Info),
        report.lines.len(),
    );
    let _ = writeln!(
        out,
        "export: {} objects, {} excluded, {} blocking, diagnostics: {errors} errors / {warnings} warnings",
        plan.total(),
        plan.excluded.len(),
        plan.blockers
            .iter()
            .filter(|d| d.severity == model::Severity::Error)
            .count()
    );
    for diagnostic in &project.diagnostics {
        let _ = writeln!(
            out,
            "  {:?} {}: {}",
            diagnostic.severity, diagnostic.code, diagnostic.message
        );
    }

    let expected = model::Counts {
        ecus: 6,
        networks: 4,
        frames: 10,
        pdus: 10,
        signals: 44,
        groups: 4,
        interfaces: 10,
        elements: 44,
        types: 44,
    };
    if counts != expected {
        let _ = writeln!(out, "MISMATCH: expected {expected:?}");
        return 1;
    }
    // The sample is a fully specified matrix: every signal declares its storage
    // type, and the one duplicate is left out by an Info line rather than a
    // warning. Under the default grouping its two same-named door signals ride
    // in two frames, so each frame gets its own element and no collision is left.
    // Each of the 44 elements owns one application type, so types equal elements.
    let levels = (
        level(model::Severity::Error),
        level(model::Severity::Warning),
        level(model::Severity::Info),
    );
    if levels != (0, 0, 28) || report.lines.len() != 28 {
        let _ = writeln!(
            out,
            "MISMATCH: levels {levels:?} of {} rows, expected (0, 0, 28) of 28",
            report.lines.len()
        );
        return 1;
    }
    if level(model::Severity::Error)
        + level(model::Severity::Warning)
        + level(model::Severity::Info)
        != report.lines.len()
    {
        let _ = writeln!(
            out,
            "MISMATCH: the levels do not split the {} report rows",
            report.lines.len()
        );
        return 1;
    }
    0
}

/// Timestamp used in the log panes.
pub fn stamp() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}
