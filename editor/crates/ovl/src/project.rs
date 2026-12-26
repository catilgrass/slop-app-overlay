//! Project discovery, module loading and fixture inventory.

use std::collections::{BTreeSet, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use slop_core::{
    AuditScreen, Diagnostic, FixtureExpectation, ModuleDefinition, ModuleRunner, ModuleSummary,
    ScreenModel, audit_module, parse_fixture_expectation, parse_module, parse_screen_model,
};

/// A project directory and everything loaded below its `modules` and `fixtures` directories.
pub struct Project {
    pub root: PathBuf,
    pub modules: Vec<LoadedModule>,
    pub fixtures: Vec<LoadedFixture>,
    pub fixture_errors: Vec<String>,
}

/// One module directory, whether or not it parsed.
pub struct LoadedModule {
    pub id: String,
    pub yaml: String,
    pub ui: String,
    pub directory: PathBuf,
    pub summary: Option<ModuleSummary>,
    pub errors: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
    pub audit_warnings: Vec<Diagnostic>,
    pub runner: Option<ModuleRunner>,
}

/// One fixture screen and its expectation.
pub struct LoadedFixture {
    pub package: String,
    pub name: String,
    pub screen: ScreenModel,
    pub expected: FixtureExpectation,
}

struct RawModule {
    id: String,
    directory: PathBuf,
    yaml: String,
    ui: String,
    definition: Option<ModuleDefinition>,
    errors: Vec<Diagnostic>,
    warnings: Vec<Diagnostic>,
}

/// Walks up from `start` to the nearest directory holding a `modules` directory.
pub fn find_project_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|directory| directory.join("modules").is_dir())
        .map(Path::to_path_buf)
}

/// Loads the project containing `start`.
pub fn load_project(start: &Path) -> Result<Project, String> {
    let root = find_project_root(start)
        .ok_or_else(|| "no project found. Run `slop-ovl init` first".to_string())?;
    load_project_root(&root)
}

/// Loads the project rooted at `root`.
pub fn load_project_root(root: &Path) -> Result<Project, String> {
    let raw_modules = load_modules(root)?;
    let (fixtures, mut fixture_errors) = load_fixtures(root)?;
    let modules = finish_modules(raw_modules, &fixtures);

    let known: BTreeSet<&str> = modules.iter().map(|module| module.id.as_str()).collect();
    for fixture in &fixtures {
        if !known.contains(fixture.expected.module.as_str()) {
            fixture_errors.push(format!(
                "fixtures/{}/{}: expected module `{}` is not in this project",
                fixture.package, fixture.name, fixture.expected.module
            ));
        }
    }

    Ok(Project {
        root: root.to_path_buf(),
        modules,
        fixtures,
        fixture_errors,
    })
}

/// Resolves module filters against the project. No filters means every module.
pub fn select_modules<'project>(
    project: &'project Project,
    filters: &[String],
) -> Result<Vec<&'project LoadedModule>, String> {
    if filters.is_empty() {
        return Ok(project.modules.iter().collect());
    }
    let mut selected: Vec<&LoadedModule> = Vec::new();
    for id in filters {
        let module = project
            .modules
            .iter()
            .find(|module| module.id == *id)
            .ok_or_else(|| format!("unknown module `{id}`"))?;
        if !selected.iter().any(|module| module.id == *id) {
            selected.push(module);
        }
    }
    Ok(selected)
}

fn load_modules(root: &Path) -> Result<Vec<RawModule>, String> {
    let modules_dir = root.join("modules");
    let entries = fs::read_dir(&modules_dir)
        .map_err(|error| format!("cannot read {}: {error}", modules_dir.display()))?;
    let mut directories: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter(|path| {
            path.file_name()
                .and_then(OsStr::to_str)
                .is_some_and(|name| !name.starts_with('.'))
        })
        .collect();
    directories.sort();

    let mut modules = Vec::with_capacity(directories.len());
    for directory in directories {
        let id = directory
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_string();
        let yaml_path = directory.join("module.yaml");
        let ui_path = directory.join("ui.xml");
        let yaml = fs::read_to_string(&yaml_path).unwrap_or_default();
        let ui = fs::read_to_string(&ui_path).unwrap_or_default();
        let mut errors = Vec::new();
        if let Err(error) = fs::read_to_string(&yaml_path) {
            errors.push(Diagnostic {
                path: "module.yaml".to_string(),
                message: format!("cannot read: {error}"),
            });
        }
        if let Err(error) = fs::read_to_string(&ui_path) {
            errors.push(Diagnostic {
                path: "ui.xml".to_string(),
                message: format!("cannot read: {error}"),
            });
        }
        if !errors.is_empty() {
            modules.push(RawModule {
                id,
                directory,
                yaml,
                ui,
                definition: None,
                errors,
                warnings: Vec::new(),
            });
            continue;
        }

        let result = parse_module(&yaml, &ui);
        let (id, definition) = result
            .module
            .map_or((id, None), |module| (module.summary().id, Some(module)));
        modules.push(RawModule {
            id,
            directory,
            yaml,
            ui,
            definition,
            errors: result.errors,
            warnings: result.warnings,
        });
    }
    Ok(modules)
}

fn finish_modules(raw_modules: Vec<RawModule>, fixtures: &[LoadedFixture]) -> Vec<LoadedModule> {
    let mut seen = HashSet::new();
    let mut modules = Vec::with_capacity(raw_modules.len());
    for raw in raw_modules {
        let RawModule {
            id,
            directory,
            yaml,
            ui,
            definition,
            mut errors,
            warnings,
        } = raw;
        let duplicate = !seen.insert(id.clone());
        if duplicate {
            errors.push(Diagnostic {
                path: "module.yaml".to_string(),
                message: format!("duplicate module id `{id}`"),
            });
        }

        let summary = definition.as_ref().map(ModuleDefinition::summary);
        let audit_warnings = if duplicate {
            Vec::new()
        } else {
            audit_for(definition.as_ref(), fixtures)
        };
        let runner = if errors.is_empty() && !duplicate {
            definition.map(ModuleRunner::new)
        } else {
            None
        };
        modules.push(LoadedModule {
            id,
            yaml,
            ui,
            directory,
            summary,
            errors,
            warnings,
            audit_warnings,
            runner,
        });
    }
    modules
}

fn audit_for(definition: Option<&ModuleDefinition>, fixtures: &[LoadedFixture]) -> Vec<Diagnostic> {
    let Some(definition) = definition else {
        return Vec::new();
    };
    let summary = definition.summary();
    let screens: Vec<AuditScreen> = fixtures
        .iter()
        .filter(|fixture| {
            fixture.expected.module == summary.id
                && summary
                    .packages
                    .iter()
                    .any(|package| package == fixture.screen.package_name())
        })
        .map(|fixture| AuditScreen {
            name: format!("{}/{}", fixture.package, fixture.name),
            screen: fixture.screen.clone(),
        })
        .collect();
    audit_module(definition, &screens)
}

fn load_fixtures(root: &Path) -> Result<(Vec<LoadedFixture>, Vec<String>), String> {
    let fixtures_dir = root.join("fixtures");
    if !fixtures_dir.exists() {
        return Ok((Vec::new(), Vec::new()));
    }
    let entries = fs::read_dir(&fixtures_dir)
        .map_err(|error| format!("cannot read {}: {error}", fixtures_dir.display()))?;
    let mut packages: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    packages.sort();

    let mut fixtures = Vec::new();
    let mut errors = Vec::new();
    for package_dir in packages {
        let package = package_dir
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_string();
        let entries = fs::read_dir(&package_dir)
            .map_err(|error| format!("cannot read {}: {error}", package_dir.display()))?;
        let mut screen_names = BTreeSet::new();
        let mut expected_names = BTreeSet::new();
        for entry in entries.filter_map(Result::ok) {
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if let Some(stem) = name.strip_suffix(".screen.json") {
                screen_names.insert(stem.to_string());
            } else if let Some(stem) = name.strip_suffix(".expected.json") {
                expected_names.insert(stem.to_string());
            }
        }
        let names: BTreeSet<String> = screen_names.union(&expected_names).cloned().collect();
        for name in names {
            let screen_path = package_dir.join(format!("{name}.screen.json"));
            let expected_path = package_dir.join(format!("{name}.expected.json"));
            if !screen_path.is_file() {
                errors.push(format!(
                    "fixtures/{package}/{name}: missing {name}.screen.json"
                ));
                continue;
            }
            if !expected_path.is_file() {
                errors.push(format!(
                    "fixtures/{package}/{name}: missing {name}.expected.json"
                ));
                continue;
            }
            let screen_text = match fs::read_to_string(&screen_path) {
                Ok(text) => text,
                Err(error) => {
                    errors.push(format!(
                        "fixtures/{package}/{name}: cannot read screen: {error}"
                    ));
                    continue;
                }
            };
            let expected_text = match fs::read_to_string(&expected_path) {
                Ok(text) => text,
                Err(error) => {
                    errors.push(format!(
                        "fixtures/{package}/{name}: cannot read expectation: {error}"
                    ));
                    continue;
                }
            };
            let screen = match parse_screen_model(&screen_text) {
                Ok(screen) => screen,
                Err(error) => {
                    errors.push(format!(
                        "fixtures/{package}/{name}: invalid screen: {error}"
                    ));
                    continue;
                }
            };
            let expected = match parse_fixture_expectation(&expected_text) {
                Ok(expected) => expected,
                Err(error) => {
                    errors.push(format!(
                        "fixtures/{package}/{name}: invalid expectation: {error}"
                    ));
                    continue;
                }
            };
            fixtures.push(LoadedFixture {
                package: package.clone(),
                name,
                screen,
                expected,
            });
        }
    }
    Ok((fixtures, errors))
}
