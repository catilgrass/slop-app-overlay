//! Global flags and output behavior shared by every `slop-ovl` command.

use std::io::{IsTerminal as _, Write};
use std::process::{Command, Stdio};

use log::debug;
use mingling::{
    ProgramCollect,
    config::{ColorOutput, QueryMode, StructuralRendererSetting, Verbosity},
    hook::ProgramHook,
    macros::arg,
    picker::{PickerArg, PickerHelper, value::Flag},
    setup::ProgramSetup,
};

const FLAG_QUIET: PickerArg<'static, Flag> = arg![quiet: Flag, 'q'];
const FLAG_NO_COLOR: PickerArg<'static, Flag> = arg![no_color: Flag];
const FLAG_NO_LOG: PickerArg<'static, Flag> = arg![no_log: Flag];
const FLAG_NO_PAGER: PickerArg<'static, Flag> = arg![no_pager: Flag];

/// How many rows a terminal is assumed to have when the environment names none.
const ASSUMED_ROWS: usize = 24;

/// Suppresses successful human result output while keeping failures visible.
///
/// The library quiet flag also hides errors. A quiet developer command still needs
/// to explain why it failed, so this setup discards only the successful stdout
/// buffer. Structured output stays readable for automation.
pub struct QuietSetup;

impl<ThisProgram> ProgramSetup<ThisProgram> for QuietSetup
where
    ThisProgram: ProgramCollect<Enum = ThisProgram>,
{
    fn setup(self, program: &mut mingling::Program<ThisProgram>) {
        let quiet = matches!(program.pick_argument(&FLAG_QUIET), Some(Flag::Active));
        if quiet {
            program.stdout_setting.verbosity = Verbosity::Quiet;
            let structured = matches!(
                program.structural_renderer_name,
                StructuralRendererSetting::Json | StructuralRendererSetting::JsonPretty
            );
            if !structured {
                program.with_hook(ProgramHook::empty().on_post_render(|info| {
                    if info.mode == QueryMode::None {
                        info.result.take_stdout();
                    }
                }));
            }
        }
    }
}

/// Applies `--no-color` and the conventional `NO_COLOR` environment switch.
pub struct ColorSetup;

impl<ThisProgram> ProgramSetup<ThisProgram> for ColorSetup
where
    ThisProgram: ProgramCollect<Enum = ThisProgram>,
{
    fn setup(self, program: &mut mingling::Program<ThisProgram>) {
        let disabled = matches!(program.pick_argument(&FLAG_NO_COLOR), Some(Flag::Active))
            || std::env::var_os("NO_COLOR").is_some();
        if disabled {
            colored::control::set_override(false);
            program.stdout_setting.color = ColorOutput::Disabled;
        } else {
            program.stdout_setting.color = ColorOutput::Enabled;
        }
    }
}

/// Starts stderr diagnostics unless `--no-log` asks for silence.
///
/// `RUST_LOG` keeps its usual meaning. `--quiet` lowers the default to errors and
/// `--verbose` raises it to debug when the environment does not name a filter.
pub struct LoggingSetup;

impl<ThisProgram> ProgramSetup<ThisProgram> for LoggingSetup
where
    ThisProgram: ProgramCollect<Enum = ThisProgram>,
{
    fn setup(self, program: &mut mingling::Program<ThisProgram>) {
        if matches!(program.pick_argument(&FLAG_NO_LOG), Some(Flag::Active)) {
            return;
        }

        let default_filter = match program.stdout_setting.verbosity {
            Verbosity::Verbose | Verbosity::Debug => "debug",
            Verbosity::Quiet => "error",
            Verbosity::Normal => "warn",
        };
        let environment = env_logger::Env::default().default_filter_or(default_filter);
        let _ = env_logger::Builder::from_env(environment)
            .format_timestamp(None)
            .try_init();
    }
}

/// Hands long successful stdout results to a terminal pager.
///
/// Paging is an output convenience, never part of the result contract. Pipes,
/// redirects, structured output, quiet output and `--no-pager` keep the text in
/// the normal stream. A pager that cannot start or accepts only part of the text
/// falls back to writing the original text to stdout.
pub struct PagerSetup;

impl<ThisProgram> ProgramSetup<ThisProgram> for PagerSetup
where
    ThisProgram: ProgramCollect<Enum = ThisProgram>,
{
    fn setup(self, program: &mut mingling::Program<ThisProgram>) {
        let structured = matches!(
            program.structural_renderer_name,
            StructuralRendererSetting::Json | StructuralRendererSetting::JsonPretty
        );
        let no_pager = matches!(program.pick_argument(&FLAG_NO_PAGER), Some(Flag::Active))
            || !std::io::stdout().is_terminal()
            || structured
            || program.stdout_setting.verbosity == Verbosity::Quiet;

        if no_pager {
            return;
        }

        program.with_hook(ProgramHook::empty().on_post_render(move |info| {
            if info.mode != QueryMode::None {
                return;
            }
            let entries = info.result.read_stdout();
            let text: String = entries.iter().map(|entry| entry.as_str()).collect();
            if text.lines().count() <= rows() {
                return;
            }
            drop(entries);
            let text: String = info.result.take_stdout().concat();
            page_or_write(&text);
            debug!(target: "slop_ovl::pager", "paged {} lines", text.lines().count());
        }));
    }
}

fn rows() -> usize {
    std::env::var("LINES")
        .ok()
        .and_then(|value| value.parse().ok())
        .filter(|rows| *rows > 0)
        .unwrap_or(ASSUMED_ROWS)
}

fn page_or_write(text: &str) {
    let pager = std::env::var("PAGER").ok();
    let command = match pager.as_deref() {
        Some("cat") => None,
        Some(value) if !value.trim().is_empty() => Some(value.trim().to_string()),
        _ => Some("less -R".to_string()),
    };

    if let Some(command) = command {
        let mut words = command.split_whitespace();
        if let Some(program) = words.next() {
            let arguments: Vec<&str> = words.collect();
            if through(program, &arguments, text) {
                return;
            }
            debug!(target: "slop_ovl::pager", "pager {program} did not accept output");
        }
    }

    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(text.as_bytes());
    let _ = stdout.flush();
}

fn through(program: &str, arguments: &[&str], text: &str) -> bool {
    let Ok(mut child) = Command::new(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .spawn()
    else {
        return false;
    };
    let written = child.stdin.take().is_some_and(|mut input| {
        input
            .write_all(text.as_bytes())
            .and_then(|()| input.flush())
            .is_ok()
    });
    let _ = child.wait();
    written
}
