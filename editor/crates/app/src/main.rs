#![doc = include_str!("../README.md")]
#![deny(missing_docs)]
#![deny(warnings)]
#![deny(rust_2018_idioms)]
#![deny(clippy::pedantic)]
#![deny(clippy::nursery)]
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod icons;
mod preview;
mod project;
mod state;
mod theme;
mod window;

use std::path::PathBuf;

use gpui::{
    App, AppContext as _, TaskExt as _, TitlebarOptions, WindowDecorations, WindowOptions, px, size,
};
use gpui_component::Root;

use crate::app::EditorView;

fn main() {
    let ui_state = state::load().normalized();
    let current = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let root = project::discover_root(&current);
    let tiling = window::is_tiling_window_manager();
    let view_state = ui_state.clone();
    gpui_platform::application().run(move |cx: &mut App| {
        gpui_component::init(cx);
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
