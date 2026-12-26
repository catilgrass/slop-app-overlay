#![doc = include_str!("../README.md")]
#![deny(missing_docs)]
#![deny(warnings)]
#![deny(rust_2018_idioms)]
#![deny(clippy::pedantic)]
#![deny(clippy::nursery)]
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod cli;
mod icons;
mod preview;
mod project;
mod state;
mod theme;
mod window;

use std::path::PathBuf;

use gpui::{
    App, AppContext as _, KeyBinding, TaskExt as _, TitlebarOptions, WindowDecorations,
    WindowOptions, actions, px, size,
};
use gpui_component::Root;

use crate::app::EditorView;

/// Key context of the editor window.
pub(crate) const EDITOR_CONTEXT: &str = "SlopEditor";

// The macro derives `PartialEq` without `Eq`, so each generated action needs the allow below.
actions!(
    slop_editor,
    [
        /// Save the active module file.
        #[allow(clippy::derive_partial_eq_without_eq)]
        Save,
        /// Show `module.yaml`.
        #[allow(clippy::derive_partial_eq_without_eq)]
        ShowYaml,
        /// Show `ui.xml`.
        #[allow(clippy::derive_partial_eq_without_eq)]
        ShowXml,
        /// Select the previous module.
        #[allow(clippy::derive_partial_eq_without_eq)]
        PreviousModule,
        /// Select the next module.
        #[allow(clippy::derive_partial_eq_without_eq)]
        NextModule,
        /// Cycle the editor theme.
        #[allow(clippy::derive_partial_eq_without_eq)]
        ToggleTheme,
        /// Toggle between source and visual editing.
        #[allow(clippy::derive_partial_eq_without_eq)]
        ToggleMode,
        /// Run the selected fixture without a device.
        #[allow(clippy::derive_partial_eq_without_eq)]
        RunFixture,
        /// Validate the selected module and its fixtures.
        #[allow(clippy::derive_partial_eq_without_eq)]
        TestProject,
        /// Build the selected module.
        #[allow(clippy::derive_partial_eq_without_eq)]
        BuildProject,
        /// Deploy the selected module to a phone.
        #[allow(clippy::derive_partial_eq_without_eq)]
        InstallProject
    ]
);

fn main() {
    let ui_state = state::load().normalized();
    let current = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let root = project::discover_root(&current);
    let tiling = window::is_tiling_window_manager();
    let view_state = ui_state.clone();
    gpui_platform::application().run(move |cx: &mut App| {
        gpui_component::init(cx);
        cx.bind_keys([
            KeyBinding::new("ctrl-s", Save, Some(EDITOR_CONTEXT)),
            KeyBinding::new("cmd-s", Save, Some(EDITOR_CONTEXT)),
            KeyBinding::new("ctrl-1", ShowYaml, Some(EDITOR_CONTEXT)),
            KeyBinding::new("cmd-1", ShowYaml, Some(EDITOR_CONTEXT)),
            KeyBinding::new("ctrl-2", ShowXml, Some(EDITOR_CONTEXT)),
            KeyBinding::new("cmd-2", ShowXml, Some(EDITOR_CONTEXT)),
            KeyBinding::new("alt-up", PreviousModule, Some(EDITOR_CONTEXT)),
            KeyBinding::new("alt-down", NextModule, Some(EDITOR_CONTEXT)),
            KeyBinding::new("ctrl-shift-l", ToggleTheme, Some(EDITOR_CONTEXT)),
            KeyBinding::new("cmd-shift-l", ToggleTheme, Some(EDITOR_CONTEXT)),
            KeyBinding::new("ctrl-shift-m", ToggleMode, Some(EDITOR_CONTEXT)),
            KeyBinding::new("cmd-shift-m", ToggleMode, Some(EDITOR_CONTEXT)),
            KeyBinding::new("ctrl-r", RunFixture, Some(EDITOR_CONTEXT)),
            KeyBinding::new("cmd-r", RunFixture, Some(EDITOR_CONTEXT)),
            KeyBinding::new("ctrl-shift-t", TestProject, Some(EDITOR_CONTEXT)),
            KeyBinding::new("cmd-shift-t", TestProject, Some(EDITOR_CONTEXT)),
            KeyBinding::new("ctrl-shift-b", BuildProject, Some(EDITOR_CONTEXT)),
            KeyBinding::new("cmd-shift-b", BuildProject, Some(EDITOR_CONTEXT)),
            KeyBinding::new("ctrl-alt-shift-i", InstallProject, Some(EDITOR_CONTEXT)),
            KeyBinding::new("cmd-alt-shift-i", InstallProject, Some(EDITOR_CONTEXT)),
        ]);
        let system_dark = theme::appearance_is_dark(cx.window_appearance());
        theme::apply(cx, ui_state.theme.resolve(system_dark));
        let bounds = window::restore_window_bounds(&ui_state, tiling, cx);
        let window_decorations = if cfg!(target_os = "linux") {
            Some(WindowDecorations::Server)
        } else {
            None
        };
        cx.open_window(
            WindowOptions {
                window_bounds: Some(bounds),
                titlebar: Some(TitlebarOptions {
                    title: Some(state::APP_TITLE.into()),
                    appears_transparent: false,
                    ..Default::default()
                }),
                window_decorations,
                window_min_size: Some(size(
                    px(state::WINDOW_MIN_WIDTH),
                    px(state::WINDOW_MIN_HEIGHT),
                )),
                ..Default::default()
            },
            move |window, cx| {
                let editor_state = view_state.clone();
                let view = cx.new(|cx| EditorView::new(window, root.clone(), editor_state, cx));
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
