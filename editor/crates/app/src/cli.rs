//! Child-process calls into the project `slop-ovl` CLI.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// One project operation the editor can ask the CLI to perform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliAction {
    /// Validate the selected module and its fixtures.
    Test {
        /// Module argument passed to the CLI.
        module: String,
    },
    /// Build the selected module.
    Build {
        /// Module argument passed to the CLI.
        module: String,
    },
    /// Deploy the selected module to a connected phone.
    Install {
        /// Module argument passed to the CLI.
        module: String,
    },
    /// Render one fixture without touching a device.
    Run {
        /// Module argument passed to the CLI.
        module: String,
        /// Fixture name passed to the CLI.
        fixture: String,
    },
    /// Plan one action for the selected fixture.
    Act {
        /// Module argument passed to the CLI.
        module: String,
        /// Fixture name passed to the CLI.
        fixture: String,
        /// Action identifier passed to the CLI.
        action: String,
    },
    /// Create a project at the selected directory.
    CreateProject {
        /// Empty directory to initialize as a project.
        path: PathBuf,
    },
}

impl CliAction {
    /// Short action name for notifications.
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Test { .. } => "test",
            Self::Build { .. } => "build",
            Self::Install { .. } => "install",
            Self::Run { .. } => "run",
            Self::Act { .. } => "action",
            Self::CreateProject { .. } => "create",
        }
    }
}

/// One completed CLI operation.
#[derive(Debug)]
pub struct CliReport {
    /// Whether the operation succeeded.
    pub ok: bool,
    /// Short result text for a notification.
    pub message: String,
    /// Structured result returned by the CLI.
    pub data: Value,
}

/// Runs one CLI operation against `project_root`.
///
/// # Errors
///
/// Returns a message when the CLI is missing, cannot start, exits without
/// structured output, or the output is not a JSON object.
pub fn execute(action: &CliAction, project_root: &Path) -> Result<CliReport, String> {
    let binary = resolve_binary()?;
    let mut command = Command::new(binary);
    command.current_dir(project_root);
    match action {
        CliAction::Test { module } => {
            command.arg("test").arg(module);
        }
        CliAction::Build { module } => {
            command.arg("build").arg(module);
        }
        CliAction::Install { module } => {
            command.arg("install").arg(module);
        }
        CliAction::Run { module, fixture } => {
            command.arg("run").arg(module).arg("--fixture").arg(fixture);
        }
        CliAction::Act {
            module,
            fixture,
            action,
        } => {
            command
                .arg("run")
                .arg(module)
                .arg("--fixture")
                .arg(fixture)
                .arg("--act")
                .arg(action);
        }
        CliAction::CreateProject { path } => {
            command.arg("create").arg(path);
        }
    }
    command
        .arg("--json")
        .arg("--quiet")
        .arg("--no-pager")
        .arg("--no-log");

    let output = command
        .output()
        .map_err(|error| format!("cannot run slop-ovl: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: Value = match serde_json::from_str::<Value>(stdout.trim()) {
        Ok(value) if value.is_object() => value,
        _ => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let detail = if stderr.trim().is_empty() {
                stdout.trim().to_string()
            } else {
                stderr.trim().to_string()
            };
            return Err(if detail.is_empty() {
                "slop-ovl returned no output".to_string()
            } else {
                detail
            });
        }
    };
    let ok = value
        .get("ok")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| output.status.success());
    let message = summarize(action, &value, ok);
    Ok(CliReport {
        ok,
        message,
        data: value,
    })
}

/// Creates a project at `path` through the project CLI.
///
/// # Errors
///
/// Returns a message when the CLI cannot run or its output is not structured.
pub fn create_project(path: &Path) -> Result<CliReport, String> {
    let cwd = path
        .parent()
        .filter(|parent| parent.is_dir())
        .unwrap_or_else(|| Path::new("."));
    execute(
        &CliAction::CreateProject {
            path: path.to_path_buf(),
        },
        cwd,
    )
}

/// Finds the CLI next to the editor, in `SLOP_OVL_BIN`, or on `PATH`.
///
/// # Errors
///
/// Returns a message when no executable candidate is present.
pub fn resolve_binary() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("SLOP_OVL_BIN") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "SLOP_OVL_BIN does not point to a file: {}",
            path.display()
        ));
    }
    if let Ok(executable) = std::env::current_exe()
        && let Some(parent) = executable.parent()
    {
        let sibling = parent.join(format!("slop-ovl{}", std::env::consts::EXE_SUFFIX));
        if sibling.is_file() {
            return Ok(sibling);
        }
    }
    let name = format!("slop-ovl{}", std::env::consts::EXE_SUFFIX);
    if let Some(paths) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&paths) {
            let candidate = directory.join(&name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err("slop-ovl was not found. Run cargo build -p slop-ovl or set SLOP_OVL_BIN.".to_string())
}

fn summarize(action: &CliAction, value: &Value, ok: bool) -> String {
    if let Some(message) = value.get("message").and_then(Value::as_str) {
        return message.to_string();
    }
    match action {
        CliAction::Test { .. } => summarize_test(value, ok),
        CliAction::Build { .. } => {
            if ok {
                let archives = value
                    .get("archives")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                format!("build ok: {archives} archive(s)")
            } else {
                "build failed".to_string()
            }
        }
        CliAction::Install { .. } => {
            if ok {
                let device = value
                    .get("device")
                    .and_then(Value::as_str)
                    .unwrap_or("phone");
                format!("installed on {device}")
            } else {
                "install failed".to_string()
            }
        }
        CliAction::Run { .. } => {
            if ok {
                let run = value
                    .get("runs")
                    .and_then(Value::as_array)
                    .and_then(|runs| runs.first());
                run.and_then(|run| run.get("matched"))
                    .and_then(Value::as_str)
                    .map_or_else(
                        || "run had no match".to_string(),
                        |matched| format!("run matched {matched}"),
                    )
            } else {
                "run failed".to_string()
            }
        }
        CliAction::Act { .. } => {
            if ok {
                let run = value
                    .get("runs")
                    .and_then(Value::as_array)
                    .and_then(|runs| runs.first());
                let act = run.and_then(|run| run.get("act"));
                let action = act
                    .and_then(|act| act.get("action"))
                    .and_then(Value::as_str)
                    .unwrap_or("action");
                let steps = act
                    .and_then(|act| act.get("result"))
                    .and_then(|result| result.get("steps"))
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                format!("action {action}: {steps} step(s)")
            } else {
                "action failed".to_string()
            }
        }
        CliAction::CreateProject { .. } => {
            if ok {
                "project created".to_string()
            } else {
                "project creation failed".to_string()
            }
        }
    }
}

fn summarize_test(value: &Value, ok: bool) -> String {
    let modules = value
        .get("modules")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let fixtures = value
        .get("fixtures")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    if ok {
        return format!("test ok: {modules} module(s), {fixtures} fixture(s)");
    }
    let mut issues = Vec::new();
    let mut collect = |messages: Option<&Value>| {
        if let Some(messages) = messages.and_then(Value::as_array) {
            issues.extend(
                messages
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string),
            );
        }
    };
    collect(value.get("errors"));
    if let Some(modules) = value.get("modules").and_then(Value::as_array) {
        for module in modules {
            collect(module.get("errors"));
        }
    }
    if let Some(fixtures) = value.get("fixtures").and_then(Value::as_array) {
        for fixture in fixtures {
            collect(fixture.get("errors"));
        }
    }
    if issues.is_empty() {
        "test failed".to_string()
    } else if issues.len() == 1 {
        format!("test failed: {}", issues[0])
    } else {
        format!("test failed: {} (+{} more)", issues[0], issues.len() - 1)
    }
}
