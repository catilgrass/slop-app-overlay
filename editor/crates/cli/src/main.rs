#![doc = include_str!("../README.md")]
#![deny(missing_docs)]
#![deny(warnings)]
#![deny(rust_2018_idioms)]
#![deny(clippy::pedantic)]
#![deny(clippy::nursery)]

use std::ffi::OsStr;
use std::fs;
use std::io::{Cursor, Write};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arg_picker::consts::UNMATCHED;
use arg_picker::prelude::*;
use arg_picker::{PickerArg, PickerNames, UnmatchedArgs};
use slop_core::{
    AuditScreen, Diagnostic, ModuleSummary, audit_module, parse_fixture_expectation, parse_module,
    parse_screen_model, release_version,
};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const USAGE: &str = "\
Usage:
  slop validate PATH
  slop pack PATH
  slop --version
  slop --help

Commands:
  validate  validate one module directory or one of its files.
  pack      validate one module and write a .slop archive.

Options for pack:
  --output FILE  write the archive to FILE. The default is ID.slop in the current directory.
  -o FILE        the short form of --output.
";

struct ModuleFiles {
    directory: PathBuf,
    module_file: PathBuf,
    ui_file: PathBuf,
}

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let Some(command) = arguments.next() else {
        eprint!("{USAGE}");
        return ExitCode::from(2);
    };
    let rest: Vec<String> = arguments.collect();
    match command.as_str() {
        "validate" => run_validate(&rest),
        "pack" => run_pack(&rest),
        "help" | "-h" | "--help" => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        "-V" | "--version" => {
            println!("slop {}", release_version());
            ExitCode::SUCCESS
        }
        _ => usage_error(&format!("unknown command \"{command}\"")),
    }
}

fn run_validate(args: &[String]) -> ExitCode {
    let path = match parse_validate_args(args) {
        Ok(path) => path,
        Err(message) => return usage_error(&message),
    };
    let files = match resolve_module_files(Path::new(&path)) {
        Ok(files) => files,
        Err(message) => return fail(&message),
    };
    let yaml = match read_module_file(&files.module_file) {
        Ok(yaml) => yaml,
        Err(message) => return fail(&message),
    };
    let ui = match read_module_file(&files.ui_file) {
        Ok(ui) => ui,
        Err(message) => return fail(&message),
    };
    let result = parse_module(&yaml, &ui);
    let mut stdout = std::io::stdout().lock();
    if let Err(error) = write_diagnostics(&mut stdout, &result) {
        return fail(&format!("cannot write output: {error}"));
    }
    if !result.is_valid() {
        return ExitCode::from(1);
    }
    let Some(module) = &result.module else {
        return ExitCode::from(1);
    };
    let summary = module.summary();
    let screens = load_audit_screens(&files.module_file, &summary);
    let audit_warnings = audit_module(module, &screens);
    if let Err(error) = write_audit_warnings(&mut stdout, &audit_warnings) {
        return fail(&format!("cannot write output: {error}"));
    }
    if let Err(error) = write_summary(&mut stdout, &summary) {
        return fail(&format!("cannot write output: {error}"));
    }
    ExitCode::SUCCESS
}

fn run_pack(args: &[String]) -> ExitCode {
    let (path, output) = match parse_pack_args(args) {
        Ok(parsed) => parsed,
        Err(message) => return usage_error(&message),
    };
    if Path::new(&path).is_file()
        && !matches!(
            Path::new(&path).file_name().and_then(OsStr::to_str),
            Some("module.yaml" | "ui.xml")
        )
    {
        return fail(&format!("{path} is not module.yaml or ui.xml"));
    }
    let files = match resolve_module_files(Path::new(&path)) {
        Ok(files) => files,
        Err(message) => return fail(&message),
    };
    let yaml = match read_module_file(&files.module_file) {
        Ok(yaml) => yaml,
        Err(message) => return fail(&message),
    };
    let ui = match read_module_file(&files.ui_file) {
        Ok(ui) => ui,
        Err(message) => return fail(&message),
    };
    let result = parse_module(&yaml, &ui);
    let summary = {
        let mut stderr = std::io::stderr().lock();
        if let Err(error) = write_diagnostics(&mut stderr, &result) {
            return fail(&format!("cannot write output: {error}"));
        }
        if !result.is_valid() {
            return ExitCode::from(1);
        }
        let Some(module) = &result.module else {
            return ExitCode::from(1);
        };
        let summary = module.summary();
        let screens = load_audit_screens(&files.module_file, &summary);
        let audit_warnings = audit_module(module, &screens);
        if let Err(error) = write_audit_warnings(&mut stderr, &audit_warnings) {
            return fail(&format!("cannot write output: {error}"));
        }
        summary
    };
    let output = match output {
        Some(path) if path.is_empty() => return usage_error("empty output path"),
        Some(path) => PathBuf::from(path),
        None => PathBuf::from(format!("{}.slop", summary.id)),
    };
    if let Err(message) = ensure_output_safe(&output, &files) {
        return fail(&message);
    }
    let icon = match read_icon(&files.directory.join("icon.png")) {
        Ok(icon) => icon,
        Err(message) => return fail(&message),
    };
    let bytes = match build_archive(&yaml, &ui, icon.as_deref()) {
        Ok(bytes) => bytes,
        Err(message) => return fail(&message),
    };
    if let Err(error) = fs::write(&output, bytes) {
        return fail(&format!("cannot write {}: {error}", output.display()));
    }
    if let Err(error) = write_stdout_line(&output.display().to_string()) {
        return fail(&format!("cannot write output: {error}"));
    }
    ExitCode::SUCCESS
}

fn parse_validate_args(args: &[String]) -> Result<String, String> {
    let raw: Vec<&str> = args.iter().map(String::as_str).collect();
    let (path, unmatched): (Option<String>, Option<UnmatchedArgs>) = raw
        .to_picker()
        .pick(positional_string())
        .pick(&UNMATCHED)
        .unpack();
    ensure_no_unmatched(unmatched)?;
    let path = path.ok_or_else(|| "missing module path".to_string())?;
    if path.is_empty() {
        return Err("empty module path".to_string());
    }
    Ok(path)
}

fn parse_pack_args(args: &[String]) -> Result<(String, Option<String>), String> {
    let raw: Vec<&str> = args.iter().map(String::as_str).collect();
    let (path, output, unmatched): (
        Option<String>,
        Option<Option<String>>,
        Option<UnmatchedArgs>,
    ) = raw
        .to_picker()
        .pick(positional_string())
        .pick(pack_output())
        .or_default()
        .pick(&UNMATCHED)
        .unpack();
    ensure_no_unmatched(unmatched)?;
    let path = path.ok_or_else(|| "missing module path".to_string())?;
    if path.is_empty() {
        return Err("empty module path".to_string());
    }
    Ok((path, output.flatten()))
}

// The workspace enables mingling's picker feature, which redirects the `arg!` macro
// through a crate this binary does not depend on.
const fn positional_string<'a>() -> PickerArg<'a, String> {
    PickerArg {
        full: PickerNames::Borrowed(&[]),
        short: None,
        positional: true,
        internal_type: PhantomData,
    }
}

// The direct constructors keep this binary independent of that workspace feature union.
const fn pack_output<'a>() -> PickerArg<'a, Option<String>> {
    PickerArg {
        full: PickerNames::Borrowed(&["output"]),
        short: Some('o'),
        positional: false,
        internal_type: PhantomData,
    }
}

fn ensure_no_unmatched(unmatched: Option<UnmatchedArgs>) -> Result<(), String> {
    let Some(unmatched) = unmatched else {
        return Ok(());
    };
    if unmatched.is_empty() {
        return Ok(());
    }
    let words = unmatched
        .iter()
        .map(|entry| format!("\"{}\"", entry.raw))
        .collect::<Vec<_>>()
        .join(", ");
    Err(format!("unexpected arguments: {words}"))
}

fn resolve_module_files(path: &Path) -> Result<ModuleFiles, String> {
    let (directory, module_file, ui_file) = if path.is_dir() {
        (
            path.to_path_buf(),
            path.join("module.yaml"),
            path.join("ui.xml"),
        )
    } else if path.is_file() {
        let directory = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        if path.file_name() == Some(OsStr::new("ui.xml")) {
            (
                directory.clone(),
                directory.join("module.yaml"),
                path.to_path_buf(),
            )
        } else {
            (
                directory.clone(),
                path.to_path_buf(),
                directory.join("ui.xml"),
            )
        }
    } else {
        return Err(format!("{} does not exist", path.display()));
    };
    if !module_file.is_file() {
        return Err(format!("{} has no module.yaml", directory.display()));
    }
    if !ui_file.is_file() {
        return Err(format!("{} has no ui.xml", directory.display()));
    }
    Ok(ModuleFiles {
        directory,
        module_file,
        ui_file,
    })
}

fn read_module_file(file: &Path) -> Result<String, String> {
    fs::read_to_string(file).map_err(|error| format!("cannot read {}: {error}", file.display()))
}

fn load_audit_screens(module_file: &Path, summary: &ModuleSummary) -> Vec<AuditScreen> {
    let Some(module_dir) = module_file.parent() else {
        return Vec::new();
    };
    let Some(root) = module_dir
        .ancestors()
        .find(|directory| directory.join("fixtures").is_dir())
    else {
        return Vec::new();
    };
    let mut screens = Vec::new();
    for package in &summary.packages {
        let directory = root.join("fixtures").join(package);
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        let mut files = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(OsStr::to_str) else {
                continue;
            };
            let Some(name) = name.strip_suffix(".screen.json") else {
                continue;
            };
            files.push((name.to_owned(), path));
        }
        files.sort_by(|left, right| left.0.cmp(&right.0));
        for (name, screen_path) in files {
            let expected_path = screen_path.with_file_name(format!("{name}.expected.json"));
            let Ok(expected_text) = fs::read_to_string(&expected_path) else {
                continue;
            };
            let Ok(expected) = parse_fixture_expectation(&expected_text) else {
                continue;
            };
            if expected.module.as_str() != summary.id.as_str() {
                continue;
            }
            let Ok(screen_text) = fs::read_to_string(&screen_path) else {
                continue;
            };
            let Ok(screen) = parse_screen_model(&screen_text) else {
                continue;
            };
            screens.push(AuditScreen {
                name: format!("{package}/{name}"),
                screen,
            });
        }
    }
    screens
}

fn ensure_output_safe(output: &Path, files: &ModuleFiles) -> Result<(), String> {
    if output.is_dir() {
        return Err(format!("{} is a directory", output.display()));
    }
    if !output.exists() {
        return Ok(());
    }
    let output_canonical = fs::canonicalize(output)
        .map_err(|error| format!("cannot resolve {}: {error}", output.display()))?;
    let module_canonical = fs::canonicalize(&files.module_file)
        .map_err(|error| format!("cannot resolve {}: {error}", files.module_file.display()))?;
    if output_canonical == module_canonical {
        return Err("refusing to overwrite module.yaml".to_string());
    }
    let ui_canonical = fs::canonicalize(&files.ui_file)
        .map_err(|error| format!("cannot resolve {}: {error}", files.ui_file.display()))?;
    if output_canonical == ui_canonical {
        return Err("refusing to overwrite ui.xml".to_string());
    }
    let icon = files.directory.join("icon.png");
    if icon.is_file() {
        let icon_canonical = fs::canonicalize(&icon)
            .map_err(|error| format!("cannot resolve {}: {error}", icon.display()))?;
        if output_canonical == icon_canonical {
            return Err("refusing to overwrite icon.png".to_string());
        }
    }
    Ok(())
}

fn read_icon(path: &Path) -> Result<Option<Vec<u8>>, String> {
    if !path.exists() {
        return Ok(None);
    }
    if !path.is_file() {
        return Err(format!("{} must be a file", path.display()));
    }
    fs::read(path)
        .map(Some)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))
}

fn build_archive(yaml: &str, ui: &str, icon: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    writer
        .start_file("module.yaml", options)
        .map_err(|error| format!("cannot write module.yaml into the archive: {error}"))?;
    writer
        .write_all(yaml.as_bytes())
        .map_err(|error| format!("cannot write module.yaml into the archive: {error}"))?;
    writer
        .start_file("ui.xml", options)
        .map_err(|error| format!("cannot write ui.xml into the archive: {error}"))?;
    writer
        .write_all(ui.as_bytes())
        .map_err(|error| format!("cannot write ui.xml into the archive: {error}"))?;
    if let Some(icon) = icon {
        writer
            .start_file("icon.png", options)
            .map_err(|error| format!("cannot write icon.png into the archive: {error}"))?;
        writer
            .write_all(icon)
            .map_err(|error| format!("cannot write icon.png into the archive: {error}"))?;
    }
    writer
        .finish()
        .map(Cursor::into_inner)
        .map_err(|error| format!("cannot finish the archive: {error}"))
}

fn write_diagnostics<W: Write>(
    writer: &mut W,
    result: &slop_core::ModuleParseResult,
) -> std::io::Result<()> {
    for diagnostic in &result.errors {
        writeln!(writer, "error: {diagnostic}")?;
    }
    for diagnostic in &result.warnings {
        writeln!(writer, "warning: {diagnostic}")?;
    }
    Ok(())
}

fn write_audit_warnings<W: Write>(writer: &mut W, warnings: &[Diagnostic]) -> std::io::Result<()> {
    for diagnostic in warnings {
        writeln!(writer, "warning: {diagnostic}")?;
    }
    Ok(())
}

fn write_summary<W: Write>(writer: &mut W, summary: &ModuleSummary) -> std::io::Result<()> {
    writeln!(writer, "module: {}", summary.id)?;
    writeln!(writer, "name: {}", summary.name)?;
    writeln!(writer, "version: {}", summary.version)?;
    writeln!(writer, "api: {}", summary.api)?;
    writeln!(writer, "packages: {}", summary.packages.join(", "))?;
    writeln!(writer, "screens: {}", summary.screens.len())?;
    writeln!(writer, "screen ids: {}", summary.screens.join(", "))?;
    writeln!(writer, "actions: {}", summary.action_count)?;
    Ok(())
}

fn write_stdout_line(text: &str) -> std::io::Result<()> {
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{text}")
}

fn usage_error(message: &str) -> ExitCode {
    eprintln!("error: {message}");
    eprint!("{USAGE}");
    ExitCode::from(2)
}

fn fail(message: &str) -> ExitCode {
    eprintln!("error: {message}");
    ExitCode::from(1)
}
