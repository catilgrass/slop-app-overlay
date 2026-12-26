//! Command declarations, chain handlers and result renderers.

use std::io::Write;
use std::path::PathBuf;

use colored::Colorize as _;
use mingling::{
    StructuralData,
    consts::UNMATCHED,
    macros::{arg, buffer, chain, dispatcher, help, r_eprintln, r_println, renderer},
    picker::{EntryPicker, PickerArg, UnmatchedArgs},
    prelude::*,
    res::ResExitCode,
};
use serde::Serialize;

use crate::{Next, build, install, project, run, scaffold, test};

dispatcher!("init", EntryInit);
dispatcher!("create", EntryCreate);
dispatcher!("test", EntryTest);
dispatcher!("build", EntryBuild);
dispatcher!("run", EntryRun);
dispatcher!("install", EntryInstall);

const ARG_OUTPUT: PickerArg<'static, Option<String>> = arg![output: Option<String>];
const ARG_FIXTURE: PickerArg<'static, Option<String>> = arg![fixture: Option<String>];
const ARG_ACT: PickerArg<'static, Option<String>> = arg![act: Option<String>];
const ARG_SERIAL: PickerArg<'static, Option<String>> = arg![serial: Option<String>];

/// A command failure, either a usage error or an operation failure.
#[derive(StructuralData, Serialize, Grouped)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub ok: bool,
    pub code: i32,
    pub message: String,
}

impl CommandError {
    fn usage(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            code: 2,
            message: message.into(),
        }
    }

    fn failure(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            code: 1,
            message: message.into(),
        }
    }
}

#[renderer(buffer)]
pub fn render_command_error(error: CommandError, ec: &mut ResExitCode) {
    ec.exit_code = error.code;
    r_eprintln!("{} {}", "error:".red().bold(), error.message);
}

/// A scaffolded project and the files it owns.
#[derive(StructuralData, Serialize, Grouped)]
#[serde(rename_all = "camelCase")]
pub struct ProjectResult {
    pub ok: bool,
    pub root: String,
    pub module: String,
    pub files: Vec<String>,
}

#[renderer(buffer)]
pub fn render_project_result(result: ProjectResult) {
    r_println!("{} {}", "ok".green().bold(), result.root);
    r_println!("module {}", result.module);
    r_println!("files {}", result.files.len());
}

#[help]
pub fn help_init(_args: EntryInit) -> RenderResult {
    let mut result = RenderResult::new();
    writeln!(result, "Usage: slop-ovl init").ok();
    writeln!(result).ok();
    writeln!(result, "Initialize a project in the current directory.").ok();
    result
}

#[help]
pub fn help_create(_args: EntryCreate) -> RenderResult {
    let mut result = RenderResult::new();
    writeln!(result, "Usage: slop-ovl create PATH").ok();
    writeln!(result).ok();
    writeln!(
        result,
        "Create a project at PATH, or initialize an empty directory."
    )
    .ok();
    result
}

#[help]
pub fn help_test(_args: EntryTest) -> RenderResult {
    let mut result = RenderResult::new();
    writeln!(result, "Usage: slop-ovl test [MODULE]...").ok();
    writeln!(result).ok();
    writeln!(
        result,
        "Validate the selected modules and check their fixtures."
    )
    .ok();
    result
}

#[help]
pub fn help_build(_args: EntryBuild) -> RenderResult {
    let mut result = RenderResult::new();
    writeln!(result, "Usage: slop-ovl build [MODULE]... [--output DIR]").ok();
    writeln!(result).ok();
    writeln!(result, "Validate and package the selected modules.").ok();
    writeln!(
        result,
        "The default output is build/ in the project root. Relative output paths resolve from the project root."
    )
    .ok();
    result
}

#[help]
pub fn help_run(_args: EntryRun) -> RenderResult {
    let mut result = RenderResult::new();
    writeln!(
        result,
        "Usage: slop-ovl run [MODULE] [--fixture NAME] [--act ACTION]"
    )
    .ok();
    writeln!(result).ok();
    writeln!(
        result,
        "Render fixtures without a device. --act returns the planned steps and next state."
    )
    .ok();
    result
}

#[help]
pub fn help_install(_args: EntryInstall) -> RenderResult {
    let mut result = RenderResult::new();
    writeln!(
        result,
        "Usage: slop-ovl install [MODULE]... [--serial SERIAL]"
    )
    .ok();
    writeln!(result).ok();
    writeln!(
        result,
        "Build the selected modules, deploy them to the debug host on a connected phone and open the host."
    )
    .ok();
    result
}

#[chain]
pub fn handle_init(args: EntryInit) -> Next {
    if args.0.into_iter().next().is_some() {
        return CommandError::usage("init takes no arguments").to_render();
    }
    match scaffold::init_current() {
        Ok(created) => ProjectResult::from_created(created).to_render(),
        Err(message) => CommandError::failure(message).to_render(),
    }
}

#[chain]
pub fn handle_create(args: EntryCreate) -> Next {
    let (path, unmatched) = args.pick(arg![Option<String>]).pick(&UNMATCHED).unwrap();
    if let Some(error) = refused(&unmatched, "create") {
        return error.to_render();
    }
    let Some(path) = path else {
        return CommandError::usage("create requires PATH").to_render();
    };
    let path = match absolute_path(&path) {
        Ok(path) => path,
        Err(message) => return CommandError::failure(message).to_render(),
    };
    match scaffold::create_at(&path) {
        Ok(created) => ProjectResult::from_created(created).to_render(),
        Err(message) => CommandError::failure(message).to_render(),
    }
}

impl ProjectResult {
    fn from_created(created: scaffold::CreatedProject) -> Self {
        Self {
            ok: true,
            root: created.root.display().to_string(),
            module: created.module,
            files: created
                .files
                .iter()
                .map(|path| path.display().to_string())
                .collect(),
        }
    }
}

pub fn refused(unmatched: &UnmatchedArgs, command: &str) -> Option<CommandError> {
    if unmatched.is_empty() {
        return None;
    }
    let words = unmatched
        .iter()
        .map(|entry| format!("`{}`", entry.raw))
        .collect::<Vec<_>>()
        .join(", ");
    Some(CommandError::usage(format!(
        "unexpected arguments for {command}: {words}"
    )))
}

fn absolute_path(path: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(path);
    if path.is_absolute() {
        return Ok(path);
    }
    std::env::current_dir()
        .map(|directory| directory.join(path))
        .map_err(|error| format!("cannot read the current directory: {error}"))
}

#[chain]
pub fn handle_test(args: EntryTest) -> Next {
    let (filters, unmatched) = args
        .pick_or_default(arg![Vec<String>])
        .pick(&UNMATCHED)
        .unwrap();
    if let Some(error) = refused(&unmatched, "test") {
        return error.to_render();
    }
    let cwd = match std::env::current_dir() {
        Ok(cwd) => cwd,
        Err(error) => {
            return CommandError::failure(format!("cannot read the current directory: {error}"))
                .to_render();
        }
    };
    let project = match project::load_project(&cwd) {
        Ok(project) => project,
        Err(message) => return CommandError::failure(message).to_render(),
    };
    let selected = match project::select_modules(&project, &filters) {
        Ok(selected) => selected,
        Err(message) => return CommandError::usage(message).to_render(),
    };
    test::run(&project, &selected).to_render()
}

#[chain]
pub fn handle_build(args: EntryBuild) -> Next {
    let (output, filters, unmatched) = args
        .pick(ARG_OUTPUT)
        .pick_or_default(arg![Vec<String>])
        .pick(&UNMATCHED)
        .unwrap();
    if let Some(error) = refused(&unmatched, "build") {
        return error.to_render();
    }
    let cwd = match std::env::current_dir() {
        Ok(cwd) => cwd,
        Err(error) => {
            return CommandError::failure(format!("cannot read the current directory: {error}"))
                .to_render();
        }
    };
    let project = match project::load_project(&cwd) {
        Ok(project) => project,
        Err(message) => return CommandError::failure(message).to_render(),
    };
    let selected = match project::select_modules(&project, &filters) {
        Ok(selected) => selected,
        Err(message) => return CommandError::usage(message).to_render(),
    };
    match build::run(&project, &selected, output.as_deref()) {
        Ok(result) => result.to_render(),
        Err(message) => CommandError::failure(message).to_render(),
    }
}

#[chain]
pub fn handle_run(args: EntryRun) -> Next {
    let (fixture, act, module, unmatched) = args
        .pick(ARG_FIXTURE)
        .pick(ARG_ACT)
        .pick(arg![Option<String>])
        .pick(&UNMATCHED)
        .unwrap();
    if let Some(error) = refused(&unmatched, "run") {
        return error.to_render();
    }
    let cwd = match std::env::current_dir() {
        Ok(cwd) => cwd,
        Err(error) => {
            return CommandError::failure(format!("cannot read the current directory: {error}"))
                .to_render();
        }
    };
    let project = match project::load_project(&cwd) {
        Ok(project) => project,
        Err(message) => return CommandError::failure(message).to_render(),
    };
    let filters: Vec<String> = module.into_iter().collect();
    let selected = match project::select_modules(&project, &filters) {
        Ok(selected) => selected,
        Err(message) => return CommandError::usage(message).to_render(),
    };
    match run::run(&project, &selected, fixture.as_deref(), act.as_deref()) {
        Ok(result) => result.to_render(),
        Err(message) => CommandError::failure(message).to_render(),
    }
}

#[chain]
pub fn handle_install(args: EntryInstall) -> Next {
    let (serial, filters, unmatched) = args
        .pick(ARG_SERIAL)
        .pick_or_default(arg![Vec<String>])
        .pick(&UNMATCHED)
        .unwrap();
    if let Some(error) = refused(&unmatched, "install") {
        return error.to_render();
    }
    let cwd = match std::env::current_dir() {
        Ok(cwd) => cwd,
        Err(error) => {
            return CommandError::failure(format!("cannot read the current directory: {error}"))
                .to_render();
        }
    };
    let project = match project::load_project(&cwd) {
        Ok(project) => project,
        Err(message) => return CommandError::failure(message).to_render(),
    };
    let selected = match project::select_modules(&project, &filters) {
        Ok(selected) => selected,
        Err(message) => return CommandError::usage(message).to_render(),
    };
    match install::run(&project, &selected, serial.as_deref()) {
        Ok(result) => result.to_render(),
        Err(message) => CommandError::failure(message).to_render(),
    }
}
