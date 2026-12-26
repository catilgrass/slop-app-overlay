//! Module validation and fixture checks for `slop-ovl test`.

use std::fmt::Write as _;

use colored::Colorize as _;
use mingling::{
    StructuralData,
    macros::{buffer, r_eprintln, r_println, renderer},
    prelude::*,
    res::ResExitCode,
};
use serde::Serialize;
use serde_json::Value;

use crate::project::{LoadedFixture, LoadedModule, Project};

/// The outcome of one fixture comparison.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixtureReport {
    pub module: String,
    pub package: String,
    pub name: String,
    pub ok: bool,
    pub errors: Vec<String>,
}

/// The validation state and fixture summary of one module.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleReport {
    pub id: String,
    pub name: String,
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub fixture_count: usize,
    pub fixture_passed: usize,
}

/// The complete result of `slop-ovl test`.
#[derive(StructuralData, Serialize, Grouped)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    pub ok: bool,
    pub project: String,
    pub modules: Vec<ModuleReport>,
    pub fixtures: Vec<FixtureReport>,
    pub errors: Vec<String>,
}

#[renderer(buffer)]
pub fn render_test_result(result: TestResult, ec: &mut ResExitCode) {
    ec.exit_code = i32::from(!result.ok);
    let mut output = String::new();
    let status = if result.ok {
        "ok".green().bold().to_string()
    } else {
        "fail".red().bold().to_string()
    };
    writeln!(output, "{status} {}", result.project).ok();
    for module in &result.modules {
        let module_status = if module.valid {
            "ok".green().to_string()
        } else {
            "fail".red().to_string()
        };
        writeln!(
            output,
            "  {} {} {}/{}",
            module_status, module.id, module.fixture_passed, module.fixture_count
        )
        .ok();
        for error in &module.errors {
            writeln!(output, "    error {}", error.red()).ok();
        }
        for warning in &module.warnings {
            writeln!(output, "    warning {}", warning.yellow()).ok();
        }
    }
    for fixture in &result.fixtures {
        if fixture.ok {
            continue;
        }
        writeln!(
            output,
            "  {} {}/{}",
            "fail".red().bold(),
            fixture.module,
            fixture.name
        )
        .ok();
        for error in &fixture.errors {
            writeln!(output, "    {}", error.red()).ok();
        }
    }
    for error in &result.errors {
        writeln!(output, "  {} {}", "error".red().bold(), error).ok();
    }
    if result.ok {
        r_println!("{}", output.trim_end());
    } else {
        r_eprintln!("{}", output.trim_end());
    }
}

/// Tests every selected module and every fixture owned by those modules.
pub fn run(project: &Project, selected: &[&LoadedModule]) -> TestResult {
    let mut result = TestResult {
        ok: false,
        project: project.root.display().to_string(),
        modules: Vec::new(),
        fixtures: Vec::new(),
        errors: project.fixture_errors.clone(),
    };
    if selected.is_empty() && project.modules.is_empty() {
        result.errors.push("project has no modules".to_string());
    }

    for module in selected {
        let valid = module.errors.is_empty() && module.runner.is_some();
        let owned_fixtures: Vec<&LoadedFixture> = project
            .fixtures
            .iter()
            .filter(|fixture| fixture.expected.module == module.id)
            .collect();
        let mut fixture_passed = 0;

        if valid {
            // UNWRAP: valid is only true when the module has a runner.
            let runner = module.runner.as_ref().unwrap();
            // UNWRAP: a runner only exists for a successfully parsed module.
            let summary = module.summary.as_ref().unwrap();
            for fixture in &owned_fixtures {
                let errors = check_fixture(module.id.as_str(), summary, runner, fixture);
                let ok = errors.is_empty();
                if ok {
                    fixture_passed += 1;
                }
                result.fixtures.push(FixtureReport {
                    module: module.id.clone(),
                    package: fixture.package.clone(),
                    name: fixture.name.clone(),
                    ok,
                    errors,
                });
            }
        }

        let mut warnings: Vec<String> = module.warnings.iter().map(ToString::to_string).collect();
        warnings.extend(module.audit_warnings.iter().map(ToString::to_string));
        result.modules.push(ModuleReport {
            id: module.id.clone(),
            name: module
                .summary
                .as_ref()
                .map_or_else(|| module.id.clone(), |summary| summary.name.clone()),
            valid,
            errors: module.errors.iter().map(ToString::to_string).collect(),
            warnings,
            fixture_count: owned_fixtures.len(),
            fixture_passed,
        });
    }

    result.ok = result.errors.is_empty()
        && result
            .modules
            .iter()
            .all(|module| module.valid && module.fixture_passed == module.fixture_count);
    result
}

fn check_fixture(
    module_id: &str,
    summary: &slop_core::ModuleSummary,
    runner: &slop_core::ModuleRunner,
    fixture: &LoadedFixture,
) -> Vec<String> {
    let mut errors = Vec::new();
    if !summary
        .packages
        .iter()
        .any(|package| package == fixture.screen.package_name())
    {
        errors.push(format!(
            "package `{}` is not listed by `{module_id}`",
            fixture.screen.package_name()
        ));
    }

    let actual = runner
        .render(&fixture.screen, &fixture.expected.state)
        .map_or(Value::Null, |render| match serde_json::to_value(render) {
            Ok(value) => value,
            Err(error) => {
                errors.push(format!("render cannot be encoded: {error}"));
                Value::Null
            }
        });
    if !json_equal(&fixture.expected.render, &actual) {
        errors.push(format!(
            "render differs: expected {}, actual {}",
            fixture.expected.render, actual
        ));
    }

    for act in &fixture.expected.acts {
        match runner.act_json(&fixture.screen, &act.action, &fixture.expected.state) {
            Ok(Some(actual)) => {
                if !json_equal(&act.result, &actual) {
                    errors.push(format!(
                        "action `{}` differs: expected {}, actual {}",
                        act.action, act.result, actual
                    ));
                }
            }
            Ok(None) => errors.push(format!(
                "action `{}` is not available for this fixture",
                act.action
            )),
            Err(error) => errors.push(format!("action `{}` failed: {error}", act.action)),
        }
    }
    errors
}

fn json_equal(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Number(expected), Value::Number(actual)) => expected.as_f64() == actual.as_f64(),
        (Value::Array(expected), Value::Array(actual)) => {
            expected.len() == actual.len()
                && expected
                    .iter()
                    .zip(actual)
                    .all(|(expected, actual)| json_equal(expected, actual))
        }
        (Value::Object(expected), Value::Object(actual)) => {
            expected.len() == actual.len()
                && expected.iter().all(|(key, value)| {
                    actual
                        .get(key)
                        .is_some_and(|actual| json_equal(value, actual))
                })
        }
        _ => expected == actual,
    }
}
