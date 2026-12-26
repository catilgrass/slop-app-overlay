#![doc = include_str!("../README.md")]
#![deny(missing_docs)]
#![deny(warnings)]
#![deny(rust_2018_idioms)]
#![deny(clippy::pedantic)]
#![deny(clippy::nursery)]

mod audit;
mod diagnostic;
mod fixture;
mod interpreter;
mod parse_module;
mod parse_screen;
mod protocol;
mod selector;
mod ui;

pub use audit::{AuditScreen, audit_module};
pub use diagnostic::{Diagnostic, ModuleParseResult};
pub use fixture::{FixtureAct, FixtureExpectation, parse_fixture_expectation};
pub use interpreter::ModuleRunner;
pub use parse_module::{ModuleSummary, parse_module};
pub use parse_screen::{ScreenModel, parse_screen_file, parse_screen_model};
pub use protocol::{
    ActionStyle, Layout, ModuleDefinition, RenderAction, RenderMetric, RenderProgress,
    RenderResult, RenderView, State, Tone,
};
pub use ui::{
    UiAction, UiDocument, UiMetric, UiProgress, UiScreen, UiSubtitle, parse_ui_document,
    write_ui_document,
};

/// Returns the release version recorded at the repository root.
#[must_use]
pub fn release_version() -> &'static str {
    include_str!("../../../../version.txt").trim()
}
