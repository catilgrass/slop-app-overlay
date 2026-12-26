//! Fixture-backed dry runs for `slop-ovl run`.

use colored::Colorize as _;
use mingling::{
    StructuralData,
    macros::{buffer, r_println, renderer},
    prelude::*,
};
use serde::Serialize;
use serde_json::Value;
use slop_core::ModuleRunner;

use crate::project::{LoadedFixture, LoadedModule, Project};

/// One dry-run action result.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunAct {
    pub action: String,
    pub result: Value,
}

/// The result of rendering one fixture without touching the device.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixtureRun {
    pub module: String,
    pub package: String,
    pub fixture: String,
    pub state: Value,
    pub matched: Option<String>,
    pub render: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub act: Option<RunAct>,
}

/// The result of `slop-ovl run`.
#[derive(StructuralData, Serialize, Grouped)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub ok: bool,
    pub project: String,
    pub runs: Vec<FixtureRun>,
}

#[renderer(buffer)]
pub fn render_run_result(result: RunResult) {
    for run in &result.runs {
        let Some(matched) = &run.matched else {
            r_println!("{}/{} unmatched", run.module, run.fixture);
            continue;
        };
        let title = run
            .render
            .get("view")
            .and_then(|view| view.get("title"))
            .and_then(Value::as_str)
            .unwrap_or("");
        r_println!(
            "{} {}/{} {} {}",
            "ok".green().bold(),
            run.module,
            run.fixture,
            matched,
            title
        );
        if let Some(act) = &run.act {
            let steps = act
                .result
                .get("steps")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            let steps = if steps == 1 {
                "step".to_string()
            } else {
                "steps".to_string()
            };
            r_println!(
                "  action {} ({} {})",
                act.action,
                act.result
                    .get("steps")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len),
                steps
            );
        }
    }
}

/// Renders selected fixtures and optionally plans one action for the selected fixture.
pub fn run(
    project: &Project,
    selected: &[&LoadedModule],
    fixture_filter: Option<&str>,
    action: Option<&str>,
) -> Result<RunResult, String> {
    if selected.is_empty() {
        return Err("project has no modules".to_string());
    }
    let invalid = selected
        .iter()
        .filter(|module| module.errors.is_empty() && module.runner.is_some())
        .count()
        != selected.len();
    if invalid {
        return Err("cannot run an invalid module".to_string());
    }
    if !project.fixture_errors.is_empty() {
        return Err(project.fixture_errors.join("; "));
    }

    let mut candidates: Vec<(&LoadedModule, &LoadedFixture)> = Vec::new();
    for module in selected {
        for fixture in &project.fixtures {
            if fixture.expected.module != module.id {
                continue;
            }
            if fixture_filter.is_some_and(|name| name != fixture.name) {
                continue;
            }
            candidates.push((module, fixture));
        }
    }
    if candidates.is_empty() {
        return Err(fixture_filter.map_or_else(
            || "no fixtures found in the selected modules".to_string(),
            |name| format!("no fixture named `{name}` in the selected modules"),
        ));
    }
    if action.is_some() && candidates.len() != 1 {
        return Err("an action dry run needs exactly one module and fixture".to_string());
    }

    let mut runs = Vec::with_capacity(candidates.len());
    for (module, fixture) in candidates {
        let Some(runner) = module.runner.as_ref() else {
            return Err(format!("module `{}` is invalid", module.id));
        };
        let Some(summary) = module.summary.as_ref() else {
            return Err(format!("module `{}` is invalid", module.id));
        };
        if !summary
            .packages
            .iter()
            .any(|package| package == fixture.screen.package_name())
        {
            return Err(format!(
                "fixture {}/{} uses package `{}` outside module `{}`",
                fixture.package,
                fixture.name,
                fixture.screen.package_name(),
                module.id
            ));
        }

        let rendered = runner.render(&fixture.screen, &fixture.expected.state);
        let matched = rendered.as_ref().map(|render| render.matched.clone());
        let render = match rendered {
            Some(render) => serde_json::to_value(render)
                .map_err(|error| format!("cannot encode render result: {error}"))?,
            None => Value::Null,
        };
        let act = match action {
            Some(action) => Some(plan_action(runner, fixture, action, &module.id)?),
            None => None,
        };
        runs.push(FixtureRun {
            module: module.id.clone(),
            package: fixture.package.clone(),
            fixture: fixture.name.clone(),
            state: Value::Object(fixture.expected.state.clone()),
            matched,
            render,
            act,
        });
    }

    Ok(RunResult {
        ok: true,
        project: project.root.display().to_string(),
        runs,
    })
}

fn plan_action(
    runner: &ModuleRunner,
    fixture: &LoadedFixture,
    action: &str,
    module_id: &str,
) -> Result<RunAct, String> {
    let result = runner
        .act_json(&fixture.screen, action, &fixture.expected.state)
        .map_err(|error| format!("action `{action}` failed: {error}"))?;
    let Some(result) = result else {
        return Err(format!(
            "action `{action}` is not available for {module_id}/{}",
            fixture.name
        ));
    };
    Ok(RunAct {
        action: action.to_string(),
        result,
    })
}
