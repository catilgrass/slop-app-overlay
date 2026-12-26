//! Project archive build for `slop-ovl build`.

use std::fs;
use std::path::Path;

use colored::Colorize as _;
use mingling::{
    StructuralData,
    macros::{buffer, r_println, renderer},
    prelude::*,
};
use serde::Serialize;

use crate::archive;
use crate::project::{LoadedModule, Project};

/// One archive written by a build.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveInfo {
    pub module: String,
    pub path: String,
    pub bytes: usize,
}

/// The result of `slop-ovl build`.
#[derive(StructuralData, Serialize, Grouped)]
#[serde(rename_all = "camelCase")]
pub struct BuildResult {
    pub ok: bool,
    pub project: String,
    pub output: String,
    pub archives: Vec<ArchiveInfo>,
}

#[renderer(buffer)]
pub fn render_build_result(result: BuildResult) {
    for archive in &result.archives {
        r_println!(
            "{} {} {}",
            "ok".green().bold(),
            archive.module,
            archive.path
        );
    }
    r_println!("{} archives {}", result.archives.len(), result.output);
}

/// Validates and writes one archive for every selected module.
pub fn run(
    project: &Project,
    selected: &[&LoadedModule],
    output: Option<&str>,
) -> Result<BuildResult, String> {
    if selected.is_empty() {
        return Err("project has no modules".to_string());
    }
    let errors: Vec<String> = selected
        .iter()
        .filter(|module| !module.errors.is_empty())
        .map(|module| {
            format!(
                "module `{}` is invalid: {}",
                module.id,
                module
                    .errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        })
        .collect();
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }

    let output = output.map_or_else(
        || project.root.join("build"),
        |output| {
            let output = Path::new(output);
            if output.is_absolute() {
                output.to_path_buf()
            } else {
                project.root.join(output)
            }
        },
    );
    if output.exists() && !output.is_dir() {
        return Err(format!("{} is not a directory", output.display()));
    }
    fs::create_dir_all(&output)
        .map_err(|error| format!("cannot create {}: {error}", output.display()))?;

    let mut archives = Vec::with_capacity(selected.len());
    for module in selected {
        let icon_path = module.directory.join("icon.png");
        let icon = if icon_path.is_file() {
            Some(
                fs::read(&icon_path)
                    .map_err(|error| format!("cannot read {}: {error}", icon_path.display()))?,
            )
        } else {
            None
        };
        let bytes = archive::pack(&module.yaml, &module.ui, icon.as_deref())?;
        let path = output.join(format!("{}.slop", module.id));
        fs::write(&path, &bytes)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        archives.push(ArchiveInfo {
            module: module.id.clone(),
            path: path.display().to_string(),
            bytes: bytes.len(),
        });
    }
    Ok(BuildResult {
        ok: true,
        project: project.root.display().to_string(),
        output: output.display().to_string(),
        archives,
    })
}
