//! Build and ADB deployment for `slop-ovl install`.

use colored::Colorize as _;
use mingling::{
    StructuralData,
    macros::{buffer, r_println, renderer},
    prelude::*,
};
use serde::Serialize;

use crate::build::{self, ArchiveInfo};
use crate::device;
use crate::project::{LoadedModule, Project};

/// The result of `slop-ovl install`.
#[derive(StructuralData, Serialize, Grouped)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    pub ok: bool,
    pub project: String,
    pub device: String,
    pub host: String,
    pub modules: Vec<String>,
    pub archives: Vec<ArchiveInfo>,
    pub launched: bool,
}

#[renderer(buffer)]
pub fn render_install_result(result: InstallResult) {
    r_println!("{} {}", "installed".green().bold(), result.modules.len());
    for module in &result.modules {
        r_println!("  {}", module);
    }
    r_println!("device {}", result.device);
    r_println!("host {}", result.host);
}

/// Builds, selects a device and deploys the selected modules to the debug host.
pub fn run(
    project: &Project,
    selected: &[&LoadedModule],
    serial: Option<&str>,
) -> Result<InstallResult, String> {
    let builds = build::run(project, selected, None)?;
    let device = device::select(serial)?;
    device::install(&device, selected)?;
    Ok(InstallResult {
        ok: true,
        project: project.root.display().to_string(),
        device: device.serial,
        host: device::HOST_PACKAGE.to_string(),
        modules: selected.iter().map(|module| module.id.clone()).collect(),
        archives: builds.archives,
        launched: true,
    })
}
