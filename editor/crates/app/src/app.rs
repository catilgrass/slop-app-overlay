//! Main editor window: module list, YAML editor, diagnostics and fixture preview.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, ClickEvent, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px, rgb,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use gpui_component::{Icon, Selectable as _, Sizable as _};
use slop_core::{Layout, ModuleRunner, State, release_version};

use crate::preview::phone_preview;
use crate::project::{FixtureEntry, FixtureKey, FixtureState, ModuleEntry, Project};
use crate::state::{self, ThemePreference, UiState};
use crate::{icons, theme, window};

const UI_STATE_SAVE_DEBOUNCE: Duration = Duration::from_millis(250);
const SIDEBAR_WIDTH: f32 = 230.;
const PREVIEW_WIDTH: f32 = 400.;
const DIAGNOSTICS_HEIGHT: f32 = 160.;

enum StatusMessage {
    Info(String),
    Error(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorFile {
    Module,
    Ui,
}

/// Main view of the module editor.
pub struct EditorView {
    project: Project,
    selected: usize,
    active_file: EditorFile,
    editor: Entity<TextareaState>,
    fixtures: FixtureState,
    status: Option<StatusMessage>,
    window_state: UiState,
    ui_state_generation: u64,
    ui_state_save_running: bool,
    _subscriptions: Vec<Subscription>,
}

impl EditorView {
    /// Builds the editor for the given project root and persisted UI state.
    pub fn new(
        window: &mut Window,
        root: PathBuf,
        ui_state: UiState,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let project = Project::load(root);
        let initial_source = project.modules.first().map(|module| module.source.clone());
        let fixtures = FixtureState::load(
            &project.root,
            project
                .modules
                .first()
                .and_then(|module| module.summary.as_ref()),
        );
        let editor = cx.new(|cx| {
            let mut state = TextareaState::new(window, cx);
            if let Some(source) = initial_source {
                state.set_value(source, window, cx);
                state.focus(window, cx);
            }
            state
        });
        let mut window_state = ui_state;
        window::sync_window_state(&mut window_state, window, cx);
        let editor_subscription = cx.subscribe(&editor, |this, state, event: &InputEvent, cx| {
            this.on_editor_event(&state, event, cx);
        });
        let bounds_subscription = cx.observe_window_bounds(window, |this, window, cx| {
            this.on_window_bounds_changed(window, cx);
        });
        let appearance_subscription = cx.observe_window_appearance(window, |this, window, cx| {
            this.on_window_appearance_changed(window, cx);
        });
        let quit_subscription = cx.on_app_quit(|this, _cx| {
            this.persist_ui_state();
            async {}
        });
        Self {
            project,
            selected: 0,
            active_file: EditorFile::Module,
            editor,
            fixtures,
            status: None,
            window_state,
            ui_state_generation: 0,
            ui_state_save_running: false,
            _subscriptions: vec![
                editor_subscription,
                bounds_subscription,
                appearance_subscription,
                quit_subscription,
            ],
        }
    }

    fn on_editor_event(
        &mut self,
        state: &Entity<TextareaState>,
        event: &InputEvent,
        cx: &mut Context<'_, Self>,
    ) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let source = state.read(cx).value().to_string();
        let active_file = self.active_file;
        let changed = {
            let Some(module) = self.project.modules.get_mut(self.selected) else {
                return;
            };
            match active_file {
                EditorFile::Module => {
                    if module.source == source {
                        false
                    } else {
                        module.source = source;
                        module.revalidate();
                        true
                    }
                }
                EditorFile::Ui => {
                    if module.ui_source == source {
                        false
                    } else {
                        module.ui_source = source;
                        module.revalidate();
                        true
                    }
                }
            }
        };
        if !changed {
            return;
        }
        self.status = None;
        self.ensure_fixtures(cx);
        cx.notify();
    }

    fn select_module(&mut self, index: usize, window: &mut Window, cx: &mut Context<'_, Self>) {
        if index == self.selected {
            return;
        }
        let Some(module) = self.project.modules.get(index) else {
            return;
        };
        let source = module.source.clone();
        self.selected = index;
        self.active_file = EditorFile::Module;
        self.editor.update(cx, |state, cx| {
            state.set_value(source, window, cx);
            state.focus(window, cx);
        });
        self.fixtures = FixtureState::default();
        self.status = None;
        self.ensure_fixtures(cx);
        cx.notify();
    }

    fn select_editor_file(
        &mut self,
        file: EditorFile,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.active_file == file {
            return;
        }
        let source = {
            let Some(module) = self.project.modules.get(self.selected) else {
                return;
            };
            match file {
                EditorFile::Module => module.source.clone(),
                EditorFile::Ui => module.ui_source.clone(),
            }
        };
        self.active_file = file;
        self.editor.update(cx, |state, cx| {
            state.set_value(source, window, cx);
            state.focus(window, cx);
        });
        self.status = None;
        cx.notify();
    }

    fn select_fixture(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        if index >= self.fixtures.cases.len() {
            return;
        }
        self.fixtures.selected = index;
        cx.notify();
    }

    fn save_selected(&mut self, cx: &mut Context<'_, Self>) {
        let source = self.editor.read(cx).value().to_string();
        let active_file = self.active_file;
        let status = {
            let Some(module) = self.project.modules.get_mut(self.selected) else {
                return;
            };
            match active_file {
                EditorFile::Module => {
                    if module.source != source {
                        module.source = source;
                        module.revalidate();
                    }
                }
                EditorFile::Ui => {
                    if module.ui_source != source {
                        module.ui_source = source;
                        module.revalidate();
                    }
                }
            }
            let yaml_written = fs::write(&module.path, &module.source);
            let ui_written = fs::write(&module.ui_path, &module.ui_source);
            match (yaml_written, ui_written) {
                (Ok(()), Ok(())) => {
                    module.saved_source = module.source.clone();
                    module.saved_ui_source = module.ui_source.clone();
                    StatusMessage::Info("Saved.".to_string())
                }
                (Err(error), _) | (_, Err(error)) => {
                    StatusMessage::Error(format!("Save failed: {error}"))
                }
            }
        };
        self.status = Some(status);
        self.ensure_fixtures(cx);
        cx.notify();
    }

    fn ensure_fixtures(&mut self, cx: &mut Context<'_, Self>) {
        let Some(summary) = self
            .project
            .modules
            .get(self.selected)
            .and_then(|module| module.summary.as_ref())
            .cloned()
        else {
            return;
        };
        let key = FixtureKey::from_summary(&summary);
        if self.fixtures.key.as_ref() == Some(&key) {
            return;
        }
        self.fixtures = FixtureState::load(&self.project.root, Some(&summary));
        cx.notify();
    }

    fn on_window_bounds_changed(&mut self, window: &Window, cx: &Context<'_, Self>) {
        if window::sync_window_state(&mut self.window_state, window, cx) {
            self.schedule_ui_state_save(cx);
        }
    }

    fn on_window_appearance_changed(&self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.window_state.theme != ThemePreference::System {
            return;
        }
        let dark = theme::appearance_is_dark(window.appearance());
        theme::apply(cx, dark);
        cx.notify();
    }

    fn on_cycle_theme(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.window_state.theme = self.window_state.theme.next();
        let dark = self
            .window_state
            .theme
            .resolve(theme::appearance_is_dark(window.appearance()));
        theme::apply(cx, dark);
        self.persist_ui_state();
        cx.notify();
    }

    fn persist_ui_state(&self) {
        state::save(&self.window_state);
    }

    fn schedule_ui_state_save(&mut self, cx: &Context<'_, Self>) {
        self.ui_state_generation = self.ui_state_generation.wrapping_add(1);
        if self.ui_state_save_running {
            return;
        }
        self.ui_state_save_running = true;
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(generation) = this.update(cx, |view, _cx| view.ui_state_generation) else {
                    break;
                };
                cx.background_executor().timer(UI_STATE_SAVE_DEBOUNCE).await;
                let Ok(keep_going) = this.update(cx, |view, _cx| {
                    if view.ui_state_generation != generation {
                        return true;
                    }
                    view.ui_state_save_running = false;
                    view.persist_ui_state();
                    false
                }) else {
                    break;
                };
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn render_header(&self, cx: &Context<'_, Self>) -> AnyElement {
        div()
            .h(px(44.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(14.))
            .bg(rgb(theme::bg_chrome()))
            .border_b_1()
            .border_color(rgb(theme::line()))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        icons::squares_four()
                            .size(px(14.))
                            .text_color(rgb(theme::accent())),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::fg_strong()))
                            .child(format!("{} {}", state::APP_TITLE, release_version())),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        icons::folder_open()
                            .size(px(12.))
                            .text_color(rgb(theme::fg_dim())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.))
                            .text_color(rgb(theme::fg_dim()))
                            .child(format!("Project: {}", self.project.root.display())),
                    ),
            )
            .child(self.theme_button(cx))
            .into_any_element()
    }

    fn theme_button(&self, cx: &Context<'_, Self>) -> AnyElement {
        let icon = match self.window_state.theme {
            ThemePreference::System => icons::desktop(),
            ThemePreference::Light => icons::sun(),
            ThemePreference::Dark => icons::moon(),
        };
        Button::new("theme-toggle")
            .icon(icon)
            .label(format!("Theme: {}", self.window_state.theme.label()))
            .small()
            .ghost()
            .on_click(cx.listener(|this, _event: &ClickEvent, window, cx| {
                this.on_cycle_theme(window, cx);
            }))
            .into_any_element()
    }

    fn render_sidebar(&self, cx: &Context<'_, Self>) -> AnyElement {
        let mut children = Vec::new();
        children.push(
            div()
                .h(px(40.))
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .px(px(12.))
                .border_b_1()
                .border_color(rgb(theme::line()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(
                            icons::stack()
                                .size(px(12.))
                                .text_color(rgb(theme::fg_dim())),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme::fg_dim()))
                                .child("Modules"),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(theme::fg_dim()))
                        .child(self.project.modules.len().to_string()),
                )
                .into_any_element(),
        );
        if let Some(error) = &self.project.load_error {
            children.push(
                div()
                    .flex_none()
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .px(px(12.))
                    .py(px(8.))
                    .child(
                        icons::warning_circle()
                            .size(px(12.))
                            .text_color(rgb(theme::warning())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(11.))
                            .text_color(rgb(theme::warning()))
                            .child(error.clone()),
                    )
                    .into_any_element(),
            );
        }
        let mut rows = Vec::new();
        for index in 0..self.project.modules.len() {
            rows.push(self.render_module_row(index, cx));
        }
        children.push(
            div()
                .id("module-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .children(rows)
                .into_any_element(),
        );
        div()
            .w(px(SIDEBAR_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::bg_chrome()))
            .border_r_1()
            .border_color(rgb(theme::line()))
            .children(children)
            .into_any_element()
    }

    fn render_module_row(&self, index: usize, cx: &Context<'_, Self>) -> AnyElement {
        let Some(module) = self.project.modules.get(index) else {
            return div().into_any_element();
        };
        let selected = index == self.selected;
        let dirty = module.is_dirty();
        let name = module_display_name(module);
        let id = module
            .summary
            .as_ref()
            .map_or_else(|| "module.yaml".to_string(), |summary| summary.id.clone());
        let (status, color) = validation_summary(module);
        let title_row = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(icons::cube().size(px(12.)).text_color(rgb(if selected {
                theme::accent()
            } else {
                theme::fg_dim()
            })))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(if selected {
                        theme::fg_strong()
                    } else {
                        theme::fg()
                    }))
                    .child(name),
            )
            .when(dirty, |this| {
                this.child(
                    icons::pencil_simple()
                        .size(px(11.))
                        .text_color(rgb(theme::accent())),
                )
            });
        div()
            .id(("module-row", index))
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(10.))
            .py(px(8.))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::bg_hover())))
            .when(selected, |this| this.bg(rgb(theme::bg_active())))
            .on_click(cx.listener(move |this, _event: &ClickEvent, window, cx| {
                this.select_module(index, window, cx);
            }))
            .child(title_row)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(rgb(theme::fg_dim()))
                    .child(id),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(validation_icon(module).size(px(11.)).text_color(rgb(color)))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(color))
                            .child(status),
                    ),
            )
            .into_any_element()
    }

    fn render_file_tab(
        &self,
        file: EditorFile,
        label: &'static str,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let active = self.active_file == file;
        div()
            .id(label)
            .flex_none()
            .px(px(7.))
            .py(px(3.))
            .rounded(px(4.))
            .cursor_pointer()
            .text_size(px(11.))
            .text_color(rgb(if active {
                theme::fg_strong()
            } else {
                theme::fg_dim()
            }))
            .when(active, |this| this.bg(rgb(theme::bg_active())))
            .child(label)
            .on_click(cx.listener(move |this, _event: &ClickEvent, window, cx| {
                this.select_editor_file(file, window, cx);
            }))
            .into_any_element()
    }

    fn render_editor_toolbar(&self, module: &ModuleEntry, cx: &Context<'_, Self>) -> AnyElement {
        let active_path = match self.active_file {
            EditorFile::Module => module.path.as_path(),
            EditorFile::Ui => module.ui_path.as_path(),
        };
        let path = active_path
            .strip_prefix(&self.project.root)
            .unwrap_or(active_path);
        div()
            .h(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .border_b_1()
            .border_color(rgb(theme::line()))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        icons::file_code()
                            .size(px(13.))
                            .text_color(rgb(theme::fg_dim())),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::fg_strong()))
                            .child(module_display_name(module)),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(self.render_file_tab(EditorFile::Module, "module.yaml", cx))
                    .child(self.render_file_tab(EditorFile::Ui, "ui.xml", cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(rgb(theme::fg_dim()))
                    .child(path.display().to_string()),
            )
            .when(module.is_dirty(), |this| {
                this.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            icons::pencil_simple()
                                .size(px(11.))
                                .text_color(rgb(theme::accent())),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(theme::accent()))
                                .child("Modified"),
                        ),
                )
            })
            .child(
                Button::new("save-module")
                    .icon(icons::floppy_disk())
                    .label("Save")
                    .small()
                    .primary()
                    .on_click(cx.listener(|this, _event: &ClickEvent, _window, cx| {
                        this.save_selected(cx);
                    })),
            )
            .into_any_element()
    }

    fn render_editor_panel(&self, cx: &Context<'_, Self>) -> AnyElement {
        let Some(module) = self.project.modules.get(self.selected) else {
            return no_module_panel(self.project.load_error.as_deref());
        };
        let toolbar = self.render_editor_toolbar(module, cx);
        let aria_label = match self.active_file {
            EditorFile::Module => "Module YAML",
            EditorFile::Ui => "Interface XML",
        };
        let editor = div().flex_1().min_h_0().p(px(12.)).child(
            Textarea::new(&self.editor)
                .h_full()
                .w_full()
                .aria_label(aria_label),
        );
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::bg_editor()))
            .child(toolbar)
            .child(editor)
            .child(self.render_diagnostics(module))
            .into_any_element()
    }

    fn render_diagnostics(&self, module: &ModuleEntry) -> AnyElement {
        let (summary, color) = validation_summary(module);
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(
                        icons::pulse()
                            .size(px(12.))
                            .text_color(rgb(theme::fg_dim())),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::fg_dim()))
                            .child("Diagnostics"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(validation_icon(module).size(px(11.)).text_color(rgb(color)))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(color))
                            .child(summary),
                    ),
            );
        let mut lines = Vec::new();
        if let Some(status) = &self.status {
            let (icon, color, text) = match status {
                StatusMessage::Info(text) => {
                    (icons::check_circle(), theme::success(), text.as_str())
                }
                StatusMessage::Error(text) => (icons::x_circle(), theme::error(), text.as_str()),
            };
            lines.push(diagnostic_line(icon, color, text.to_string()));
        }
        for error in &module.errors {
            lines.push(diagnostic_line(
                icons::x_circle(),
                theme::error(),
                format!("error: {error}"),
            ));
        }
        for warning in &module.warnings {
            lines.push(diagnostic_line(
                icons::warning_circle(),
                theme::warning(),
                format!("warning: {warning}"),
            ));
        }
        if module.errors.is_empty() && module.warnings.is_empty() && self.status.is_none() {
            lines.push(diagnostic_line(
                icons::check_circle(),
                theme::success(),
                "No issues.".to_string(),
            ));
        }
        let body = div()
            .id("diagnostics-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(3.))
            .children(lines);
        div()
            .h(px(DIAGNOSTICS_HEIGHT))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(12.))
            .py(px(8.))
            .bg(rgb(theme::bg_chrome()))
            .border_t_1()
            .border_color(rgb(theme::line()))
            .child(header)
            .child(body)
            .into_any_element()
    }

    fn render_preview_panel(&self, cx: &Context<'_, Self>) -> AnyElement {
        let header = div()
            .h(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .px(px(12.))
            .border_b_1()
            .border_color(rgb(theme::line()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(icons::eye().size(px(12.)).text_color(rgb(theme::fg_dim())))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::fg_dim()))
                            .child("Preview"),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(theme::fg_dim()))
                    .child(self.fixture_count_label()),
            );
        div()
            .w(px(PREVIEW_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::bg_chrome()))
            .border_l_1()
            .border_color(rgb(theme::line()))
            .child(header)
            .child(self.render_preview_content(cx))
            .into_any_element()
    }

    fn fixture_count_label(&self) -> String {
        let Some(module) = self.project.modules.get(self.selected) else {
            return String::new();
        };
        if !module.is_valid() {
            return String::new();
        }
        match self.fixtures.cases.len() {
            0 => String::new(),
            1 => "1 fixture".to_string(),
            count => format!("{count} fixtures"),
        }
    }

    fn render_preview_content(&self, cx: &Context<'_, Self>) -> AnyElement {
        let Some(module) = self.project.modules.get(self.selected) else {
            return empty_preview(
                icons::cube(),
                "Select a module to preview.",
                theme::fg_dim(),
            );
        };
        let Some(runner) = module.runner.as_ref() else {
            return empty_preview(
                icons::warning_circle(),
                "Fix the validation errors to preview.",
                theme::warning(),
            );
        };
        if let Some(error) = &self.fixtures.error {
            return empty_preview(icons::x_circle(), error, theme::error());
        }
        if self.fixtures.cases.is_empty() {
            return empty_preview(
                icons::file_text(),
                "No fixtures found for this module.",
                theme::fg_dim(),
            );
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(self.render_fixture_selector(cx))
            .child(self.render_preview_body(runner))
            .into_any_element()
    }

    fn render_fixture_selector(&self, cx: &Context<'_, Self>) -> AnyElement {
        let multiple_packages = self
            .fixtures
            .key
            .as_ref()
            .is_some_and(|key| key.packages.len() > 1);
        let mut buttons = Vec::new();
        for (index, case) in self.fixtures.cases.iter().enumerate() {
            let label = if multiple_packages {
                format!("{}/{}", case.package, case.name)
            } else {
                case.name.clone()
            };
            buttons.push(
                Button::new(("fixture-button", index))
                    .icon(icons::file_text())
                    .label(label)
                    .small()
                    .ghost()
                    .selected(index == self.fixtures.selected)
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.select_fixture(index, cx);
                    }))
                    .into_any_element(),
            );
        }
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .px(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(rgb(theme::line()))
            .children(buttons)
            .into_any_element()
    }

    fn render_preview_body(&self, runner: &ModuleRunner) -> AnyElement {
        let Some(case) = self.fixtures.cases.get(self.fixtures.selected) else {
            return empty_preview(icons::eye(), "Select a fixture.", theme::fg_dim());
        };
        let mut children = vec![preview_fixture_info(case)];
        match runner.render(&case.screen, &case.expected.state) {
            Some(result) => {
                let matched = result.matched;
                match result.view {
                    Some(view) => {
                        children.push(preview_result_info(&matched, view.layout));
                        children.push(phone_preview(&view));
                    }
                    None => children.push(message_panel(
                        icons::warning_circle(),
                        "The matched screen has no view.",
                        theme::warning(),
                    )),
                }
            }
            None => children.push(message_panel(
                icons::warning_circle(),
                "This fixture does not match the module.",
                theme::warning(),
            )),
        }
        if !case.expected.state.is_empty() {
            children.push(state_block(&case.expected.state));
        }
        div()
            .id("preview-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(10.))
            .px(px(12.))
            .py(px(12.))
            .children(children)
            .into_any_element()
    }
}

impl Render for EditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(theme::bg_editor()))
            .text_color(rgb(theme::fg()))
            .font_family("Noto Sans")
            .text_size(px(13.))
            .child(self.render_header(cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(cx))
                    .child(self.render_editor_panel(cx))
                    .child(self.render_preview_panel(cx)),
            )
    }
}

fn module_display_name(module: &ModuleEntry) -> String {
    module
        .summary
        .as_ref()
        .map_or_else(|| module.directory.clone(), |summary| summary.name.clone())
}

fn validation_summary(module: &ModuleEntry) -> (String, u32) {
    match (module.errors.is_empty(), module.warnings.is_empty()) {
        (true, true) => ("Valid".to_string(), theme::success()),
        (true, false) => (
            count_label(module.warnings.len(), "warning", "warnings"),
            theme::warning(),
        ),
        (false, true) => (
            count_label(module.errors.len(), "error", "errors"),
            theme::error(),
        ),
        (false, false) => (
            format!(
                "{}, {}",
                count_label(module.errors.len(), "error", "errors"),
                count_label(module.warnings.len(), "warning", "warnings")
            ),
            theme::error(),
        ),
    }
}

fn validation_icon(module: &ModuleEntry) -> Icon {
    if !module.errors.is_empty() {
        icons::x_circle()
    } else if !module.warnings.is_empty() {
        icons::warning_circle()
    } else {
        icons::check_circle()
    }
}

fn count_label(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("1 {singular}")
    } else {
        format!("{count} {plural}")
    }
}

fn diagnostic_line(icon: Icon, color: u32, text: String) -> AnyElement {
    div()
        .flex()
        .items_start()
        .gap(px(5.))
        .child(icon.size(px(11.)).text_color(rgb(color)))
        .child(
            div()
                .flex_1()
                .text_size(px(11.))
                .text_color(rgb(color))
                .child(text),
        )
        .into_any_element()
}

fn no_module_panel(error: Option<&str>) -> AnyElement {
    let (icon, color, message) = error.map_or_else(
        || (icons::cube(), theme::fg_dim(), "No module selected."),
        |error| (icons::warning_circle(), theme::warning(), error),
    );
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .p(px(24.))
        .child(icon.size(px(24.)).text_color(rgb(color)))
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(color))
                .child(message.to_string()),
        )
        .into_any_element()
}

fn empty_preview(icon: Icon, message: &str, color: u32) -> AnyElement {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .p(px(16.))
        .child(icon.size(px(24.)).text_color(rgb(color)))
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(color))
                .child(message.to_string()),
        )
        .into_any_element()
}

fn message_panel(icon: Icon, message: &str, color: u32) -> AnyElement {
    div()
        .w_full()
        .flex()
        .items_start()
        .gap(px(6.))
        .rounded(px(6.))
        .bg(rgb(theme::bg_raised()))
        .p(px(10.))
        .child(icon.size(px(12.)).text_color(rgb(color)))
        .child(
            div()
                .flex_1()
                .text_size(px(12.))
                .text_color(rgb(color))
                .child(message.to_string()),
        )
        .into_any_element()
}

fn preview_fixture_info(case: &FixtureEntry) -> AnyElement {
    info_line(
        icons::file_text(),
        format!("Fixture: {}/{}", case.package, case.name),
    )
}

fn preview_result_info(matched: &str, layout: Layout) -> AnyElement {
    let layout_name = match layout {
        Layout::List => "list",
        Layout::Grid => "grid",
        Layout::Pager => "pager",
    };
    info_line(
        icons::cube(),
        format!("Matched screen: {matched}, layout: {layout_name}"),
    )
}

fn info_line(icon: Icon, text: String) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(icon.size(px(11.)).text_color(rgb(theme::fg_dim())))
        .child(
            div()
                .text_size(px(11.))
                .text_color(rgb(theme::fg_dim()))
                .child(text),
        )
        .into_any_element()
}

fn state_block(state: &State) -> AnyElement {
    let text = serde_json::to_string(state).unwrap_or_else(|_| "{}".to_string());
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .rounded(px(6.))
        .bg(rgb(theme::bg_raised()))
        .border_1()
        .border_color(rgb(theme::line_strong()))
        .p(px(8.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    icons::brackets_curly()
                        .size(px(11.))
                        .text_color(rgb(theme::fg_dim())),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(theme::fg_dim()))
                        .child("State"),
                ),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(rgb(theme::fg()))
                .child(text),
        )
        .into_any_element()
}
