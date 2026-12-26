use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use slop_core::{ModuleRunner, parse_fixture_expectation, parse_module, parse_screen_model};

#[test]
fn fixtures_match_expected_renders_and_actions() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut runners = load_modules(&root)?;
    assert!(!runners.is_empty(), "no modules found");

    let mut screen_files = Vec::new();
    collect_files(&root.join("fixtures"), ".screen.json", &mut screen_files)?;
    screen_files.sort();
    assert!(!screen_files.is_empty(), "no screen fixtures found");

    for screen_file in screen_files {
        let screen = parse_screen_file(&screen_file)?;
        let expected_file = expected_path(&screen_file)?;
        let expected_text = fs::read_to_string(&expected_file)
            .map_err(|error| format!("cannot read {}: {error}", expected_file.display()))?;
        let expected = parse_fixture_expectation(&expected_text)?;
        let runner = runners.get_mut(&expected.module).ok_or_else(|| {
            format!(
                "{} names unknown module {}",
                expected_file.display(),
                expected.module
            )
        })?;
        let summary = runner.summary();
        if !summary
            .packages
            .iter()
            .any(|package| package == screen.package_name())
        {
            return Err(format!(
                "{}: {} is not listed by {}",
                screen_file.display(),
                screen.package_name(),
                expected.module
            ));
        }

        let actual_render = runner
            .render(&screen, &expected.state)
            .map_or(Ok(Value::Null), serde_json::to_value)
            .map_err(|error| format!("cannot encode render result: {error}"))?;
        assert!(
            json_equal(&expected.render, &actual_render),
            "{} render differs\nexpected: {}\nactual: {}",
            screen_file.display(),
            expected.render,
            actual_render
        );

        for act in expected.acts {
            let actual = runner
                .act_json(&screen, &act.action, &expected.state)?
                .ok_or_else(|| {
                    format!(
                        "{}: action {} returned null",
                        expected_file.display(),
                        act.action
                    )
                })?;
            assert!(
                json_equal(&act.result, &actual),
                "{} action {} differs\nexpected: {}\nactual: {}",
                expected_file.display(),
                act.action,
                act.result,
                actual
            );
        }
    }
    Ok(())
}

#[test]
fn first_recharge_entry_starts_unselected() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let runners = load_modules(&root)?;
    let runner = runners
        .get("com.greenpoint.android.mc10086.activity")
        .ok_or_else(|| "missing China Mobile module".to_string())?;
    let screen = parse_screen_file(
        &root
            .join("fixtures/com.greenpoint.android.mc10086.activity/recharge_selected.screen.json"),
    )?;
    let state = Default::default();
    let render = runner
        .render(&screen, &state)
        .ok_or_else(|| "no render for first recharge entry".to_string())?;
    assert_eq!(render.matched, "cmcc_recharge");
    assert_eq!(
        render.view.as_ref().map(|view| view.title.as_str()),
        Some("选择充值金额")
    );
    Ok(())
}

fn load_modules(root: &Path) -> Result<HashMap<String, ModuleRunner>, String> {
    let modules_dir = root.join("modules");
    let mut module_dirs = Vec::new();
    for entry in fs::read_dir(&modules_dir)
        .map_err(|error| format!("cannot read {}: {error}", modules_dir.display()))?
    {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.is_dir() {
            module_dirs.push(path);
        }
    }
    module_dirs.sort();
    let mut runners = HashMap::new();
    for directory in module_dirs {
        let file = directory.join("module.yaml");
        let ui_file = directory.join("ui.xml");
        let yaml = fs::read_to_string(&file)
            .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
        let ui = fs::read_to_string(&ui_file)
            .map_err(|error| format!("cannot read {}: {error}", ui_file.display()))?;
        let result = parse_module(&yaml, &ui);
        if !result.errors.is_empty() {
            return Err(format!(
                "{} has errors: {}",
                file.display(),
                format_diagnostics(&result.errors)
            ));
        }
        if !result.warnings.is_empty() {
            return Err(format!(
                "{} has warnings: {}",
                file.display(),
                format_diagnostics(&result.warnings)
            ));
        }
        let Some(module) = result.module else {
            return Err(format!("{} parsed without a module", file.display()));
        };
        let runner = ModuleRunner::new(module);
        let id = runner.summary().id;
        if runners.insert(id.clone(), runner).is_some() {
            return Err(format!("duplicate module id {id}"));
        }
    }
    Ok(runners)
}

fn format_diagnostics(diagnostics: &[slop_core::Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

fn expected_path(screen_file: &Path) -> Result<PathBuf, String> {
    let name = screen_file
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or_else(|| format!("{} has no valid file name", screen_file.display()))?;
    let stem = name
        .strip_suffix(".screen.json")
        .ok_or_else(|| format!("{} is not a screen fixture", screen_file.display()))?;
    let path = screen_file.with_file_name(format!("{stem}.expected.json"));
    if !path.is_file() {
        return Err(format!("missing expectation for {}", screen_file.display()));
    }
    Ok(path)
}

fn parse_screen_file(path: &Path) -> Result<slop_core::ScreenModel, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    parse_screen_model(&text).map_err(|error| format!("{}: {error}", path.display()))
}

fn collect_files(directory: &Path, suffix: &str, files: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(directory)
        .map_err(|error| format!("cannot read {}: {error}", directory.display()))?
    {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.is_dir() {
            collect_files(&path, suffix, files)?;
        } else if path
            .file_name()
            .and_then(OsStr::to_str)
            .is_some_and(|name| name.ends_with(suffix))
        {
            files.push(path);
        }
    }
    Ok(())
}

fn json_equal(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Number(expected), Value::Number(actual)) => expected.as_f64() == actual.as_f64(),
        (Value::Array(expected), Value::Array(actual)) => {
            expected.len() == actual.len()
                && expected
                    .iter()
                    .zip(actual)
                    .all(|(left, right)| json_equal(left, right))
        }
        (Value::Object(expected), Value::Object(actual)) => {
            expected.len() == actual.len()
                && expected.iter().all(|(key, value)| {
                    actual
                        .get(key)
                        .is_some_and(|other| json_equal(value, other))
                })
        }
        _ => expected == actual,
    }
}
