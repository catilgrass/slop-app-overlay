#![doc = include_str!("../README.md")]
#![deny(missing_docs)]
#![deny(warnings)]
#![deny(rust_2018_idioms)]
#![deny(clippy::pedantic)]
#![deny(clippy::nursery)]

use std::fmt::Write as _;
use std::io::Write;

use mingling::{
    hook::ProgramHook,
    macros::{buffer, gen_program, help, r_eprintln, r_print, renderer},
    prelude::*,
    res::ResExitCode,
    setup::{
        DirectoryEnvironmentSetup, ExitCodeSetup,
        picker::{HelpFlagSetup, StructuralRendererSetup, VerboseSetup, VersionSetup},
    },
};
use slop_core::release_version;

mod archive;
mod build;
mod commands;
mod device;
mod install;
mod project;
mod run;
mod scaffold;
mod setup;
mod test;

fn main() {
    let mut program = ThisProgram::new();
    program.with_setup(HelpFlagSetup::default());
    program.with_setup(VersionSetup::default());
    program.with_setup(VerboseSetup::default());
    program.with_setup(StructuralRendererSetup);
    program.with_setup(setup::QuietSetup);
    program.with_setup(setup::ColorSetup);
    program.with_setup(setup::LoggingSetup);
    program.with_setup(setup::PagerSetup);
    program.with_setup(ExitCodeSetup);
    program.with_setup(DirectoryEnvironmentSetup);
    program.with_hook(ProgramHook::<ThisProgram>::empty().on_version(|info| {
        writeln!(info.result, "slop-ovl {}", release_version()).ok();
    }));
    program.exec_and_exit();
}

#[help]
pub(crate) fn help_root(_args: EntryFallback) -> RenderResult {
    let mut result = RenderResult::new();
    result.print(root_help_text());
    result
}

#[renderer(buffer)]
pub(crate) fn render_entry_fallback(args: EntryFallback, ec: &mut ResExitCode) {
    if args.0.is_empty() {
        r_print!("{}", root_help_text());
    } else {
        ec.exit_code = 2;
        r_eprintln!("error: unknown command `{}`", args.0.join(" "));
    }
}

fn root_help_text() -> String {
    let mut result = String::new();
    writeln!(result, "Usage: slop-ovl <COMMAND> [OPTIONS]").ok();
    writeln!(result).ok();
    writeln!(result, "Commands:").ok();
    writeln!(
        result,
        "  init     initialize a project in the current directory"
    )
    .ok();
    writeln!(result, "  create   create a project at a path").ok();
    writeln!(result, "  run      dry run a module from fixtures").ok();
    writeln!(result, "  test     validate modules and fixtures").ok();
    writeln!(result, "  build    package modules as .slop archives").ok();
    writeln!(result, "  install  deploy modules to a phone through ADB").ok();
    writeln!(result).ok();
    writeln!(result, "Global options:").ok();
    writeln!(result, "  -h, --help       show help").ok();
    writeln!(result, "  -v, --version    show the release version").ok();
    writeln!(result, "  -V, --verbose    show detailed diagnostics").ok();
    writeln!(result, "  -q, --quiet      hide successful output").ok();
    writeln!(result, "      --json       write a structured result").ok();
    writeln!(
        result,
        "      --json-pretty  write an indented structured result"
    )
    .ok();
    writeln!(result, "      --no-pager   do not page long output").ok();
    writeln!(result, "      --no-log     silence runtime diagnostics").ok();
    writeln!(result, "      --no-color   disable colored output").ok();
    result
}

gen_program!();
