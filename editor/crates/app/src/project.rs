//! Project loading for the editor.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use slop_core::{
    Diagnostic, FixtureExpectation, ModuleDefinition, ModuleParseResult, ModuleRunner,
    ModuleSummary, ScreenModel, parse_fixture_expectation, parse_module, parse_screen_model,
};

/// Modules and fixture files loaded from one repository root.
pub struct Project {
    /// Repository root holding `modules/` and `fixtures/`.
    pub root: PathBuf,
    /// Loaded module entries in directory-name order.
    pub modules: Vec<ModuleEntry>,
    /// Problems found while scanning the project.
    pub load_error: Option<String>,
}

/// One editable module and its current validation result.
pub struct ModuleEntry {
    /// Directory name under `modules/`.
    pub directory: String,
    /// Path to the module YAML file.
    pub path: PathBuf,
    /// Current YAML editor buffer.
    pub source: String,
    /// Last successfully saved YAML buffer.
    pub saved_source: String,
    /// Path to the module interface XML file.
    pub ui_path: PathBuf,
    /// Current XML editor buffer.
    pub ui_source: String,
    /// Last successfully saved XML buffer.
    pub saved_ui_source: String,
    /// Current validation errors.
    pub errors: Vec<Diagnostic>,
    /// Current validation warnings.
    pub warnings: Vec<Diagnostic>,
    /// Parsed module summary when validation succeeds.
    pub summary: Option<ModuleSummary>,
    /// Runner used to preview fixtures when validation succeeds.
    pub runner: Option<ModuleRunner>,
}

impl ModuleEntry {
    fn new(
        directory: String,
        path: PathBuf,
        source: String,
        ui_path: PathBuf,
        ui_source: String,
    ) -> Self {
        let mut entry = Self {
            directory,
            path,
            saved_source: source.clone(),
            source,
            ui_path,
            saved_ui_source: ui_source.clone(),
            ui_source,
            errors: Vec::new(),
            warnings: Vec::new(),
            summary: None,
            runner: None,
        };
        entry.revalidate();
        entry
    }

    /// Re-runs parsing and validation for the current buffer.
    pub fn revalidate(&mut self) {
        let result: ModuleParseResult = parse_module(&self.source, &self.ui_source);
        self.summary = result.module.as_ref().map(ModuleDefinition::summary);
        self.runner = result.module.map(ModuleRunner::new);
        self.errors = result.errors;
        self.warnings = result.warnings;
    }

    /// Returns whether the buffer differs from the last saved file.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.source != self.saved_source || self.ui_source != self.saved_ui_source
    }

    /// Returns whether validation produced a runner.
    #[must_use]
    pub const fn is_valid(&self) -> bool {
        self.runner.is_some()
    }
}

/// One fixture screen and its expected result.
#[derive(Debug, Clone)]
pub struct FixtureEntry {
    /// Fixture name without the `.expected.json` suffix.
    pub name: String,
    /// Package directory holding the fixture.
    pub package: String,
    /// Screen snapshot for the fixture.
    pub screen: ScreenModel,
    /// Expected render and action results.
    pub expected: FixtureExpectation,
}

/// Identity of the fixture set for one module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureKey {
    /// Module identifier.
    pub module_id: String,
    /// Packages declared by the module.
    pub packages: Vec<String>,
}

impl FixtureKey {
    /// Builds a key from a module summary.
    #[must_use]
    pub fn from_summary(summary: &ModuleSummary) -> Self {
        Self {
            module_id: summary.id.clone(),
            packages: summary.packages.clone(),
        }
    }
}

/// Current fixture selection and load result.
#[derive(Debug, Default)]
pub struct FixtureState {
    /// Key of the loaded fixture set.
    pub key: Option<FixtureKey>,
    /// Loaded fixture cases.
    pub cases: Vec<FixtureEntry>,
    /// Load error for the current fixture set.
    pub error: Option<String>,
    /// Selected case index.
    pub selected: usize,
}

impl FixtureState {
    /// Loads fixture cases for one module summary.
    #[must_use]
    pub fn load(root: &Path, summary: Option<&ModuleSummary>) -> Self {
        let Some(summary) = summary else {
            return Self::default();
        };
        let key = FixtureKey::from_summary(summary);
        match load_fixture_cases(root, summary) {
            Ok(cases) => Self {
                key: Some(key),
                cases,
                error: None,
                selected: 0,
            },
            Err(error) => Self {
                key: Some(key),
                cases: Vec::new(),
                error: Some(error),
                selected: 0,
            },
        }
    }
}

impl Project {
    /// Builds a placeholder for when no project is open.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            root: PathBuf::new(),
            modules: Vec::new(),
            load_error: None,
        }
    }

    /// Loads every module under `root/modules`.
    #[must_use]
    pub fn load(root: PathBuf) -> Self {
        let modules_dir = root.join("modules");
        if !modules_dir.is_dir() {
            return Self {
                root,
                modules: Vec::new(),
                load_error: Some(format!(
                    "No modules directory at {}.",
                    modules_dir.display()
                )),
            };
        }
        let mut candidates = Vec::new();
        if let Err(error) = collect_module_dirs(&modules_dir, &mut candidates) {
            return Self {
                root,
                modules: Vec::new(),
                load_error: Some(error),
            };
        }
        candidates.sort();
        let mut modules = Vec::new();
        let mut errors = Vec::new();
        for directory in candidates {
            let file = directory.join("module.yaml");
            let ui_file = directory.join("ui.xml");
            let directory_name = directory
                .file_name()
                .and_then(OsStr::to_str)
                .unwrap_or("module")
                .to_owned();
            let source = match fs::read_to_string(&file) {
                Ok(source) => source,
                Err(error) => {
                    errors.push(format!("cannot read {}: {error}", file.display()));
                    continue;
                }
            };
            let ui_source = match fs::read_to_string(&ui_file) {
                Ok(ui_source) => ui_source,
                Err(error) => {
                    errors.push(format!("cannot read {}: {error}", ui_file.display()));
                    continue;
                }
            };
            modules.push(ModuleEntry::new(
                directory_name,
                file,
                source,
                ui_file,
                ui_source,
            ));
        }
        if modules.is_empty() && errors.is_empty() {
            errors.push(format!("No modules found under {}.", modules_dir.display()));
        }
        Self {
            root,
            modules,
            load_error: (!errors.is_empty()).then(|| errors.join("\n")),
        }
    }
}

/// Walks upward from `start` to the first directory containing a `modules` directory.
#[must_use]
pub fn discover_root(start: &Path) -> PathBuf {
    start
        .ancestors()
        .find(|directory| directory.join("modules").is_dir())
        .map_or_else(|| start.to_path_buf(), Path::to_path_buf)
}

fn collect_module_dirs(modules_dir: &Path, modules: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(modules_dir)
        .map_err(|error| format!("cannot read {}: {error}", modules_dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.is_dir() && path.join("module.yaml").is_file() {
            modules.push(path);
        }
    }
    Ok(())
}

fn load_fixture_cases(root: &Path, summary: &ModuleSummary) -> Result<Vec<FixtureEntry>, String> {
    let mut entries = Vec::new();
    for package in &summary.packages {
        load_package_fixtures(root, package, summary, &mut entries)?;
    }
    entries.sort_by(|left, right| {
        left.package
            .cmp(&right.package)
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(entries)
}

fn load_package_fixtures(
    root: &Path,
    package: &str,
    summary: &ModuleSummary,
    entries: &mut Vec<FixtureEntry>,
) -> Result<(), String> {
    let directory = root.join("fixtures").join(package);
    if !directory.is_dir() {
        return Ok(());
    }
    let mut files = Vec::new();
    let listing = fs::read_dir(&directory)
        .map_err(|error| format!("cannot read {}: {error}", directory.display()))?;
    for entry in listing {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path
            .file_name()
            .and_then(OsStr::to_str)
            .is_some_and(|name| name.ends_with(".expected.json"))
        {
            files.push(path);
        }
    }
    files.sort();
    for file in files {
        load_fixture_file(package, summary, &file, entries)?;
    }
    Ok(())
}

fn load_fixture_file(
    package: &str,
    summary: &ModuleSummary,
    file: &Path,
    entries: &mut Vec<FixtureEntry>,
) -> Result<(), String> {
    let name = file
        .file_name()
        .and_then(OsStr::to_str)
        .and_then(|name| name.strip_suffix(".expected.json"))
        .ok_or_else(|| format!("{} is not an expected fixture file", file.display()))?;
    let text = fs::read_to_string(file)
        .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
    let expected =
        parse_fixture_expectation(&text).map_err(|error| format!("{}: {error}", file.display()))?;
    if expected.module != summary.id {
        return Ok(());
    }
    let screen_path = file.with_file_name(format!("{name}.screen.json"));
    let screen_text = fs::read_to_string(&screen_path)
        .map_err(|error| format!("cannot read {}: {error}", screen_path.display()))?;
    let screen = parse_screen_model(&screen_text)
        .map_err(|error| format!("{}: {error}", screen_path.display()))?;
    if !summary
        .packages
        .iter()
        .any(|candidate| candidate == screen.package_name())
    {
        return Err(format!(
            "{}: {} is not listed by {}",
            screen_path.display(),
            screen.package_name(),
            summary.id
        ));
    }
    entries.push(FixtureEntry {
        name: name.to_owned(),
        package: package.to_owned(),
        screen,
        expected,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{FixtureState, Project};

    #[test]
    fn loads_the_shipped_module_and_its_fixtures() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let project = Project::load(root.clone());
        assert!(project.load_error.is_none(), "{:?}", project.load_error);
        let Some(module) = project
            .modules
            .iter()
            .find(|module| module.directory == "com.example.slop")
        else {
            // PANIC: the test verifies the editor against the module shipped in this repository.
            panic!("com.example.slop module was not loaded");
        };
        assert_eq!(module.directory, "com.example.slop");
        assert!(module.is_valid());
        let fixtures = FixtureState::load(&root, module.summary.as_ref());
        assert!(fixtures.error.is_none(), "{:?}", fixtures.error);
        assert!(fixtures.cases.iter().any(|case| case.name == "home"));
        assert!(fixtures.cases.iter().any(|case| case.name == "unmatched"));
    }
}
