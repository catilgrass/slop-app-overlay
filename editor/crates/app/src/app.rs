//! Main editor window: modules, visual and source editing, diagnostics, previews and project commands.

mod projects;

use std::fs;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, ClickEvent, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px, rgb,
};
use gpui_component::WindowExt as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Editor, EditorState, Input, InputEvent, InputState};
use gpui_component::notification::Notification;
use gpui_component::slider::{Slider, SliderEvent, SliderState, SliderValue};
use gpui_component::{Disableable as _, Icon, Selectable as _, Sizable as _};
use num_traits::ToPrimitive as _;
use serde_json::Value;
use slop_core::{
    ActionStyle, Layout, ModuleRunner, State, Tone, UiAction, UiDocument, UiMetric, UiScreen,
    UiSubtitle, parse_ui_document, release_version, write_ui_document,
};

use crate::cli::{self, CliAction};
use crate::preview::{
    PreviewActionHandler, action_icon, hue_color, phone_preview, phone_preview_interactive,
    ui_screen_preview_interactive,
};
use crate::project::{FixtureEntry, FixtureKey, FixtureState, ModuleEntry, Project};
use crate::state::{self, ThemePreference, UiState};
use crate::{
    BuildProject, EDITOR_CONTEXT, InstallProject, NextModule, PreviousModule, RunFixture, Save,
    ShowXml, ShowYaml, TestProject, ToggleMode, ToggleTheme, icons, theme, window,
};
use projects::{ProjectList, ProjectTask};

const UI_STATE_SAVE_DEBOUNCE: Duration = Duration::from_millis(250);
const SIDEBAR_WIDTH: f32 = 230.;
const PREVIEW_WIDTH: f32 = 400.;
const DIAGNOSTICS_HEIGHT: f32 = 160.;
const HOST_ICONS: [(&str, &str); 9] = [
    ("phone", "Phone"),
    ("chat", "Chat"),
    ("bolt", "Bolt"),
    ("home", "Home"),
    ("back", "Back"),
    ("close", "Close"),
    ("family", "Family"),
    ("confirm", "Confirm"),
    ("help", "Help"),
];

enum StatusMessage {
    Info(String),
    Error(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorMode {
    Source,
    Visual,
}

struct VisualState {
    document: UiDocument,
    screen: usize,
    action: Option<usize>,
    metric: Option<usize>,
}

struct VisualInputs {
    title: Entity<InputState>,
    subtitle: Entity<InputState>,
    action_label: Entity<InputState>,
    metric_label: Entity<InputState>,
    metric_value: Entity<InputState>,
    metric_unit: Entity<InputState>,
    hue_slider: Entity<SliderState>,
    _subscriptions: Vec<Subscription>,
}

#[derive(Clone, Copy)]
enum MetricField {
    Label,
    Value,
    Unit,
}

struct FakeActionTrace {
    action: String,
    result: Value,
}

struct FakeRunState {
    module: String,
    fixture: String,
    trace: Option<FakeActionTrace>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorFile {
    Module,
    Ui,
}

impl EditorFile {
    const fn language(self) -> &'static str {
        match self {
            Self::Module => "yaml",
            Self::Ui => "html",
        }
    }
}

/// Main view of the module editor.
pub struct EditorView {
    project: Project,
    selected: usize,
    active_file: EditorFile,
    editor: Entity<EditorState>,
    fixtures: FixtureState,
    cli_command: Option<CliAction>,
    fake_run: Option<FakeRunState>,
    mode: EditorMode,
    visual: Option<VisualState>,
    visual_inputs: VisualInputs,
    status: Option<StatusMessage>,
    window_state: UiState,
    ui_state_generation: u64,
    ui_state_save_running: bool,
    project_open: bool,
    project_list: ProjectList,
    project_task: Option<ProjectTask>,
    _subscriptions: Vec<Subscription>,
}

impl EditorView {
    /// Builds the project picker with persisted UI state.
    pub fn new(window: &mut Window, ui_state: UiState, cx: &mut Context<'_, Self>) -> Self {
        let project = Project::empty();
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx);
            state.set_highlighter(EditorFile::Module.language(), cx);
            state
        });
        let mut window_state = ui_state;
        window::sync_window_state(&mut window_state, window, cx);
        let visual_inputs = Self::create_visual_inputs(window, cx);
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
            fixtures: FixtureState::default(),
            cli_command: None,
            fake_run: None,
            mode: EditorMode::Source,
            visual: None,
            visual_inputs,
            status: None,
            window_state,
            ui_state_generation: 0,
            ui_state_save_running: false,
            project_open: false,
            project_list: ProjectList::load(),
            project_task: None,
            _subscriptions: vec![
                editor_subscription,
                bounds_subscription,
                appearance_subscription,
                quit_subscription,
            ],
        }
    }

    fn create_visual_inputs(window: &mut Window, cx: &mut Context<'_, Self>) -> VisualInputs {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Screen title"));
        let subtitle = cx.new(|cx| InputState::new(window, cx).placeholder("Subtitle"));
        let action_label = cx.new(|cx| InputState::new(window, cx).placeholder("Button text"));
        let metric_label = cx.new(|cx| InputState::new(window, cx).placeholder("Metric label"));
        let metric_value = cx.new(|cx| InputState::new(window, cx).placeholder("Data key"));
        let metric_unit = cx.new(|cx| InputState::new(window, cx).placeholder("Unit"));
        let hue_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(359.0)
                .step(1.0)
                .default_value(0.0)
        });
        let subscriptions = vec![
            cx.subscribe(&title, |this, state, event: &InputEvent, cx| {
                this.on_visual_title_event(&state, event, cx);
            }),
            cx.subscribe(&subtitle, |this, state, event: &InputEvent, cx| {
                this.on_visual_subtitle_event(&state, event, cx);
            }),
            cx.subscribe(&action_label, |this, state, event: &InputEvent, cx| {
                this.on_visual_action_label_event(&state, event, cx);
            }),
            cx.subscribe(&metric_label, |this, state, event: &InputEvent, cx| {
                this.on_visual_metric_event(&state, event, cx, MetricField::Label);
            }),
            cx.subscribe(&metric_value, |this, state, event: &InputEvent, cx| {
                this.on_visual_metric_event(&state, event, cx, MetricField::Value);
            }),
            cx.subscribe(&metric_unit, |this, state, event: &InputEvent, cx| {
                this.on_visual_metric_event(&state, event, cx, MetricField::Unit);
            }),
            cx.subscribe(&hue_slider, |this, _state, event: &SliderEvent, cx| {
                this.on_visual_hue_event(event, cx);
            }),
        ];
        VisualInputs {
            title,
            subtitle,
            action_label,
            metric_label,
            metric_value,
            metric_unit,
            hue_slider,
            _subscriptions: subscriptions,
        }
    }

    fn on_editor_event(
        &mut self,
        state: &Entity<EditorState>,
        event: &InputEvent,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.project_open || !matches!(event, InputEvent::Change) {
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
        self.fake_run = None;
        self.status = None;
        self.ensure_fixtures(cx);
        cx.notify();
    }

    fn on_visual_title_event(
        &mut self,
        state: &Entity<InputState>,
        event: &InputEvent,
        cx: &mut Context<'_, Self>,
    ) {
        if self.mode != EditorMode::Visual || !matches!(event, InputEvent::Change) {
            return;
        }
        let title = state.read(cx).value().to_string();
        let changed = {
            let Some(visual) = self.visual.as_mut() else {
                return;
            };
            let index = visual.screen;
            let Some(screen) = visual.document.screens.get_mut(index) else {
                return;
            };
            if screen.title == title {
                false
            } else {
                screen.title = title;
                true
            }
        };
        if changed {
            self.sync_visual_source(cx);
        }
    }

    fn on_visual_subtitle_event(
        &mut self,
        state: &Entity<InputState>,
        event: &InputEvent,
        cx: &mut Context<'_, Self>,
    ) {
        if self.mode != EditorMode::Visual || !matches!(event, InputEvent::Change) {
            return;
        }
        let value = state.read(cx).value().to_string();
        let changed = {
            let Some(visual) = self.visual.as_mut() else {
                return;
            };
            let screen_index = visual.screen;
            let Some(screen) = visual.document.screens.get_mut(screen_index) else {
                return;
            };
            match screen.subtitle.as_mut() {
                Some(UiSubtitle::Literal(text) | UiSubtitle::Reference(text)) => {
                    if *text == value {
                        false
                    } else {
                        *text = value;
                        true
                    }
                }
                None => {
                    if value.is_empty() {
                        false
                    } else {
                        screen.subtitle = Some(UiSubtitle::Literal(value));
                        true
                    }
                }
            }
        };
        if changed {
            self.sync_visual_source(cx);
        }
    }

    fn on_visual_metric_event(
        &mut self,
        state: &Entity<InputState>,
        event: &InputEvent,
        cx: &mut Context<'_, Self>,
        field: MetricField,
    ) {
        if self.mode != EditorMode::Visual || !matches!(event, InputEvent::Change) {
            return;
        }
        let value = state.read(cx).value().to_string();
        let changed = {
            let Some(visual) = self.visual.as_mut() else {
                return;
            };
            let Some(metric_index) = visual.metric else {
                return;
            };
            let screen_index = visual.screen;
            let Some(metric) = visual
                .document
                .screens
                .get_mut(screen_index)
                .and_then(|screen| screen.metrics.get_mut(metric_index))
            else {
                return;
            };
            match field {
                MetricField::Label => {
                    if metric.label == value {
                        false
                    } else {
                        metric.label = value;
                        true
                    }
                }
                MetricField::Value => {
                    if metric.value_ref == value {
                        false
                    } else {
                        metric.value_ref = value;
                        true
                    }
                }
                MetricField::Unit => {
                    if metric.unit == value {
                        false
                    } else {
                        metric.unit = value;
                        true
                    }
                }
            }
        };
        if changed {
            self.sync_visual_source(cx);
        }
    }

    fn on_visual_action_label_event(
        &mut self,
        state: &Entity<InputState>,
        event: &InputEvent,
        cx: &mut Context<'_, Self>,
    ) {
        if self.mode != EditorMode::Visual || !matches!(event, InputEvent::Change) {
            return;
        }
        let label = state.read(cx).value().to_string();
        let changed = {
            let Some(visual) = self.visual.as_mut() else {
                return;
            };
            let Some(action_index) = visual.action else {
                return;
            };
            let screen_index = visual.screen;
            let Some(action) = visual
                .document
                .screens
                .get_mut(screen_index)
                .and_then(|screen| screen.actions.get_mut(action_index))
            else {
                return;
            };
            if action.label == label {
                false
            } else {
                action.label = label;
                true
            }
        };
        if changed {
            self.sync_visual_source(cx);
        }
    }

    fn on_visual_hue_event(&mut self, event: &SliderEvent, cx: &mut Context<'_, Self>) {
        if self.mode != EditorMode::Visual {
            return;
        }
        let value = match event {
            SliderEvent::Change(SliderValue::Single(value))
            | SliderEvent::Release(SliderValue::Single(value)) => *value,
            _ => return,
        };
        let Some(hue) = value.round().clamp(0.0, 359.0).to_u16() else {
            return;
        };
        let changed = {
            let Some(visual) = self.visual.as_mut() else {
                return;
            };
            let Some(action_index) = visual.action else {
                return;
            };
            let screen_index = visual.screen;
            let Some(action) = visual
                .document
                .screens
                .get_mut(screen_index)
                .and_then(|screen| screen.actions.get_mut(action_index))
            else {
                return;
            };
            if action.hue == Some(hue) {
                false
            } else {
                action.hue = Some(hue);
                true
            }
        };
        if changed {
            self.sync_visual_source(cx);
        }
    }

    fn sync_visual_source(&mut self, cx: &mut Context<'_, Self>) {
        let Some(source) = self
            .visual
            .as_ref()
            .map(|visual| write_ui_document(&visual.document))
        else {
            return;
        };
        let Some(module) = self.project.modules.get_mut(self.selected) else {
            return;
        };
        if module.ui_source == source {
            return;
        }
        module.ui_source = source;
        module.revalidate();
        self.status = None;
        self.ensure_fixtures(cx);
        cx.notify();
    }

    fn set_visual_title_input(
        &self,
        title: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.visual_inputs
            .title
            .update(cx, |state, cx| state.set_value(title, window, cx));
    }

    fn set_visual_action_input(
        &self,
        label: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.visual_inputs
            .action_label
            .update(cx, |state, cx| state.set_value(label, window, cx));
    }

    fn set_visual_subtitle_input(
        &self,
        subtitle: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.visual_inputs
            .subtitle
            .update(cx, |state, cx| state.set_value(subtitle, window, cx));
    }

    fn set_visual_metric_inputs(
        &self,
        label: String,
        value: String,
        unit: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.visual_inputs
            .metric_label
            .update(cx, |state, cx| state.set_value(label, window, cx));
        self.visual_inputs
            .metric_value
            .update(cx, |state, cx| state.set_value(value, window, cx));
        self.visual_inputs
            .metric_unit
            .update(cx, |state, cx| state.set_value(unit, window, cx));
    }

    fn sync_visual_metric_inputs(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let metric = self.visual.as_ref().and_then(|visual| {
            let screen = visual.document.screens.get(visual.screen)?;
            let metric = visual.metric.and_then(|index| screen.metrics.get(index))?;
            Some((
                metric.label.clone(),
                metric.value_ref.clone(),
                metric.unit.clone(),
            ))
        });
        let (label, value, unit) = metric.unwrap_or_default();
        self.set_visual_metric_inputs(label, value, unit, window, cx);
    }

    fn sync_visual_inputs(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(visual) = self.visual.as_ref() else {
            return;
        };
        let Some(screen) = visual.document.screens.get(visual.screen) else {
            return;
        };
        let title = screen.title.clone();
        let subtitle =
            screen
                .subtitle
                .as_ref()
                .map_or_else(String::new, |subtitle| match subtitle {
                    UiSubtitle::Literal(text) | UiSubtitle::Reference(text) => text.clone(),
                });
        let label = visual
            .action
            .and_then(|index| screen.actions.get(index))
            .map_or_else(String::new, |action| action.label.clone());
        self.set_visual_title_input(title, window, cx);
        self.set_visual_subtitle_input(subtitle, window, cx);
        self.set_visual_action_input(label, window, cx);
        self.sync_visual_metric_inputs(window, cx);
    }

    fn focus_visual_title(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.visual_inputs
            .title
            .update(cx, |state, cx| state.focus(window, cx));
    }

    fn matched_ui_screen_id(&self) -> Option<String> {
        let module = self.project.modules.get(self.selected)?;
        let runner = module.runner.as_ref()?;
        let case = self.fixtures.cases.get(self.fixtures.selected)?;
        let result = runner.render(&case.screen, &case.expected.state)?;
        runner.ui_screen_for(&result.matched).map(str::to_string)
    }

    fn find_fixture_for_screen(&self, ui_screen_id: &str) -> Option<usize> {
        let module = self.project.modules.get(self.selected)?;
        let runner = module.runner.as_ref()?;
        self.fixtures.cases.iter().position(|case| {
            runner
                .render(&case.screen, &case.expected.state)
                .is_some_and(|result| runner.ui_screen_for(&result.matched) == Some(ui_screen_id))
        })
    }

    fn load_visual_state(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Result<(), String> {
        let source = self
            .project
            .modules
            .get(self.selected)
            .map(|module| module.ui_source.clone())
            .ok_or_else(|| "no module is selected".to_string())?;
        let document = parse_ui_document(&source)?;
        if document.screens.is_empty() {
            return Err("ui.xml has no screens".to_string());
        }
        let previous_screen = self
            .visual
            .as_ref()
            .and_then(|visual| visual.document.screens.get(visual.screen))
            .map(|screen| screen.id.clone());
        let matched_screen = self.matched_ui_screen_id();
        let screen = previous_screen
            .as_deref()
            .and_then(|id| document.screens.iter().position(|screen| screen.id == id))
            .or_else(|| {
                matched_screen
                    .as_deref()
                    .and_then(|id| document.screens.iter().position(|screen| screen.id == id))
            })
            .unwrap_or(0);
        self.visual = Some(VisualState {
            document,
            screen,
            action: None,
            metric: None,
        });
        let screen_id = self
            .visual
            .as_ref()
            .and_then(|visual| visual.document.screens.get(visual.screen))
            .map(|screen| screen.id.clone());
        if let Some(screen_id) = screen_id
            && let Some(fixture) = self.find_fixture_for_screen(&screen_id)
        {
            self.fixtures.selected = fixture;
        }
        self.sync_visual_inputs(window, cx);
        Ok(())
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
        self.fake_run = None;
        self.visual = None;
        self.fixtures = FixtureState::default();
        self.status = None;
        self.ensure_fixtures(cx);
        if self.mode == EditorMode::Source {
            self.editor.update(cx, |state, cx| {
                state.set_highlighter(EditorFile::Module.language(), cx);
                state.set_value(source, window, cx);
                state.focus(window, cx);
            });
            cx.notify();
            return;
        }
        match self.load_visual_state(window, cx) {
            Ok(()) => {
                self.focus_visual_title(window, cx);
                cx.notify();
            }
            Err(error) => {
                self.mode = EditorMode::Source;
                self.active_file = EditorFile::Ui;
                let source = self
                    .project
                    .modules
                    .get(self.selected)
                    .map(|module| module.ui_source.clone());
                if let Some(source) = source {
                    self.editor.update(cx, |state, cx| {
                        state.set_highlighter(EditorFile::Ui.language(), cx);
                        state.set_value(source, window, cx);
                        state.focus(window, cx);
                    });
                }
                window.push_notification(
                    Notification::error(format!("ui.xml is not ready for visual editing: {error}")),
                    cx,
                );
                cx.notify();
            }
        }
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
            state.set_highlighter(file.language(), cx);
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
        self.fake_run = None;
        cx.notify();
    }

    fn save_selected(&mut self, cx: &mut Context<'_, Self>) -> bool {
        if self.mode == EditorMode::Visual
            && self
                .project
                .modules
                .get(self.selected)
                .is_some_and(|module| !module.is_dirty())
        {
            // Visual mode serializes ui.xml; clean modules keep their original file.
            return true;
        }
        let source = self.editor.read(cx).value().to_string();
        let active_file = self.active_file;
        let visual_mode = self.mode == EditorMode::Visual;
        let visual_source = self
            .visual
            .as_ref()
            .map(|visual| write_ui_document(&visual.document));
        let (status, saved) = {
            let Some(module) = self.project.modules.get_mut(self.selected) else {
                return false;
            };
            if visual_mode {
                let Some(visual_source) = visual_source else {
                    return false;
                };
                if module.ui_source != visual_source {
                    module.ui_source = visual_source;
                    module.revalidate();
                }
            } else {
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
            }
            let yaml_written = fs::write(&module.path, &module.source);
            let ui_written = fs::write(&module.ui_path, &module.ui_source);
            match (yaml_written, ui_written) {
                (Ok(()), Ok(())) => {
                    module.saved_source = module.source.clone();
                    module.saved_ui_source = module.ui_source.clone();
                    (StatusMessage::Info("Saved.".to_string()), true)
                }
                (Err(error), _) | (_, Err(error)) => {
                    (StatusMessage::Error(format!("Save failed: {error}")), false)
                }
            }
        };
        self.status = Some(status);
        self.ensure_fixtures(cx);
        cx.notify();
        saved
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

    fn on_save_action(&mut self, _action: &Save, _window: &mut Window, cx: &mut Context<'_, Self>) {
        self.save_selected(cx);
    }

    fn on_show_yaml(
        &mut self,
        _action: &ShowYaml,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.ensure_source_mode(window, cx);
        self.select_editor_file(EditorFile::Module, window, cx);
    }

    fn on_show_xml(&mut self, _action: &ShowXml, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.ensure_source_mode(window, cx);
        self.select_editor_file(EditorFile::Ui, window, cx);
    }

    fn on_previous_module(
        &mut self,
        _action: &PreviousModule,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.select_neighbor(false, window, cx);
    }

    fn on_next_module(
        &mut self,
        _action: &NextModule,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.select_neighbor(true, window, cx);
    }

    fn select_neighbor(&mut self, forward: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        let count = self.project.modules.len();
        if count == 0 {
            return;
        }
        let target = if forward {
            if self.selected + 1 == count {
                0
            } else {
                self.selected + 1
            }
        } else if self.selected == 0 {
            count - 1
        } else {
            self.selected - 1
        };
        self.select_module(target, window, cx);
    }

    fn on_toggle_theme(
        &mut self,
        _action: &ToggleTheme,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.on_cycle_theme(window, cx);
    }

    fn on_toggle_mode(
        &mut self,
        _action: &ToggleMode,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.toggle_editor_mode(window, cx);
    }

    fn toggle_editor_mode(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        match self.mode {
            EditorMode::Source => self.enter_visual_mode(window, cx),
            EditorMode::Visual => self.leave_visual_mode(window, cx),
        }
    }

    fn enter_visual_mode(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.mode == EditorMode::Visual {
            return;
        }
        match self.load_visual_state(window, cx) {
            Ok(()) => {
                self.mode = EditorMode::Visual;
                self.fake_run = None;
                self.focus_visual_title(window, cx);
                cx.notify();
            }
            Err(error) => {
                window.push_notification(
                    Notification::error(format!("ui.xml is not ready for visual editing: {error}")),
                    cx,
                );
            }
        }
    }

    fn leave_visual_mode(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.mode != EditorMode::Visual {
            return;
        }
        self.mode = EditorMode::Source;
        self.fake_run = None;
        self.sync_editor_to_selected(window, cx);
        cx.notify();
    }

    fn ensure_source_mode(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.mode == EditorMode::Visual {
            self.leave_visual_mode(window, cx);
        }
    }

    fn sync_editor_to_selected(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(module) = self.project.modules.get(self.selected) else {
            return;
        };
        let source = match self.active_file {
            EditorFile::Module => module.source.clone(),
            EditorFile::Ui => module.ui_source.clone(),
        };
        let source_changed = self.editor.read(cx).value() != source;
        let file = self.active_file;
        self.editor.update(cx, |state, cx| {
            state.set_highlighter(file.language(), cx);
            if source_changed {
                state.set_value(source, window, cx);
            }
            state.focus(window, cx);
        });
    }

    fn select_visual_screen(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.mode != EditorMode::Visual {
            return;
        }
        {
            let Some(visual) = self.visual.as_mut() else {
                return;
            };
            if index >= visual.document.screens.len() || visual.screen == index {
                return;
            }
            visual.screen = index;
            visual.action = None;
            visual.metric = None;
        }
        let screen_id = self
            .visual
            .as_ref()
            .and_then(|visual| visual.document.screens.get(visual.screen))
            .map(|screen| screen.id.clone());
        if let Some(screen_id) = screen_id
            && let Some(fixture) = self.find_fixture_for_screen(&screen_id)
        {
            self.fixtures.selected = fixture;
        }
        self.sync_visual_inputs(window, cx);
        cx.notify();
    }

    fn select_visual_action(
        &mut self,
        action_id: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let index = self.visual.as_ref().and_then(|visual| {
            let screen = visual.document.screens.get(visual.screen)?;
            screen
                .actions
                .iter()
                .position(|action| action.id == action_id)
        });
        let Some(index) = index else {
            return;
        };
        self.select_visual_action_index(index, window, cx);
    }

    fn select_visual_action_index(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.mode != EditorMode::Visual {
            return;
        }
        let selected = self.visual.as_ref().and_then(|visual| {
            let screen = visual.document.screens.get(visual.screen)?;
            screen
                .actions
                .get(index)
                .map(|action| (action.label.clone(), action.hue))
        });
        let Some((label, hue)) = selected else {
            return;
        };
        if let Some(visual) = self.visual.as_mut() {
            visual.action = Some(index);
            visual.metric = None;
        }
        self.set_visual_action_input(label, window, cx);
        self.set_visual_hue_value(hue.unwrap_or_default(), window, cx);
        cx.notify();
    }

    fn select_visual_metric_index(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.mode != EditorMode::Visual {
            return;
        }
        let exists = self.visual.as_ref().is_some_and(|visual| {
            visual
                .document
                .screens
                .get(visual.screen)
                .is_some_and(|screen| index < screen.metrics.len())
        });
        if !exists {
            return;
        }
        if let Some(visual) = self.visual.as_mut() {
            visual.metric = Some(index);
            visual.action = None;
        }
        self.set_visual_action_input(String::new(), window, cx);
        self.sync_visual_metric_inputs(window, cx);
        cx.notify();
    }

    fn set_visual_layout(&mut self, layout: Layout, cx: &mut Context<'_, Self>) {
        if self.mode != EditorMode::Visual {
            return;
        }
        let changed = {
            let Some(visual) = self.visual.as_mut() else {
                return;
            };
            let screen_index = visual.screen;
            let Some(screen) = visual.document.screens.get_mut(screen_index) else {
                return;
            };
            if screen.layout == layout {
                false
            } else {
                screen.layout = layout;
                true
            }
        };
        if changed {
            self.sync_visual_source(cx);
        }
    }

    fn set_visual_action_icon(&mut self, icon: &str, cx: &mut Context<'_, Self>) {
        if self.mode != EditorMode::Visual {
            return;
        }
        let changed = {
            let Some(visual) = self.visual.as_mut() else {
                return;
            };
            let Some(action_index) = visual.action else {
                return;
            };
            let screen_index = visual.screen;
            let Some(action) = visual
                .document
                .screens
                .get_mut(screen_index)
                .and_then(|screen| screen.actions.get_mut(action_index))
            else {
                return;
            };
            if action.icon == icon {
                false
            } else {
                action.icon = icon.to_string();
                true
            }
        };
        if changed {
            self.sync_visual_source(cx);
        }
    }

    fn set_visual_action_style(&mut self, style: ActionStyle, cx: &mut Context<'_, Self>) {
        if self.mode != EditorMode::Visual {
            return;
        }
        let changed = {
            let Some(visual) = self.visual.as_mut() else {
                return;
            };
            let Some(action_index) = visual.action else {
                return;
            };
            let screen_index = visual.screen;
            let Some(action) = visual
                .document
                .screens
                .get_mut(screen_index)
                .and_then(|screen| screen.actions.get_mut(action_index))
            else {
                return;
            };
            if action.style == style {
                false
            } else {
                action.style = style;
                true
            }
        };
        if changed {
            self.sync_visual_source(cx);
        }
    }

    fn set_visual_action_hue(
        &mut self,
        hue: Option<u16>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.mode != EditorMode::Visual {
            return;
        }
        let changed = {
            let Some(visual) = self.visual.as_mut() else {
                return;
            };
            let Some(action_index) = visual.action else {
                return;
            };
            let screen_index = visual.screen;
            let Some(action) = visual
                .document
                .screens
                .get_mut(screen_index)
                .and_then(|screen| screen.actions.get_mut(action_index))
            else {
                return;
            };
            if action.hue == hue {
                false
            } else {
                action.hue = hue;
                true
            }
        };
        self.set_visual_hue_value(hue.unwrap_or_default(), window, cx);
        if changed {
            self.sync_visual_source(cx);
        }
    }

    fn set_visual_hue_value(&self, hue: u16, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.visual_inputs
            .hue_slider
            .update(cx, |state, cx| state.set_value(f32::from(hue), window, cx));
    }

    fn set_visual_metric_tone(&mut self, tone: Tone, cx: &mut Context<'_, Self>) {
        if self.mode != EditorMode::Visual {
            return;
        }
        let changed = {
            let Some(visual) = self.visual.as_mut() else {
                return;
            };
            let Some(metric_index) = visual.metric else {
                return;
            };
            let screen_index = visual.screen;
            let Some(metric) = visual
                .document
                .screens
                .get_mut(screen_index)
                .and_then(|screen| screen.metrics.get_mut(metric_index))
            else {
                return;
            };
            if metric.tone == tone {
                false
            } else {
                metric.tone = tone;
                true
            }
        };
        if changed {
            self.sync_visual_source(cx);
        }
    }

    fn set_visual_metric_precision(&mut self, precision: u8, cx: &mut Context<'_, Self>) {
        if self.mode != EditorMode::Visual {
            return;
        }
        let changed = {
            let Some(visual) = self.visual.as_mut() else {
                return;
            };
            let Some(metric_index) = visual.metric else {
                return;
            };
            let screen_index = visual.screen;
            let Some(metric) = visual
                .document
                .screens
                .get_mut(screen_index)
                .and_then(|screen| screen.metrics.get_mut(metric_index))
            else {
                return;
            };
            if metric.precision == precision {
                false
            } else {
                metric.precision = precision;
                true
            }
        };
        if changed {
            self.sync_visual_source(cx);
        }
    }

    fn selected_module_argument(&self) -> Option<String> {
        self.project.modules.get(self.selected).map(|module| {
            module
                .summary
                .as_ref()
                .map_or_else(|| module.directory.clone(), |summary| summary.id.clone())
        })
    }

    fn selected_fixture_name(&self) -> Option<String> {
        self.fixtures
            .cases
            .get(self.fixtures.selected)
            .map(|fixture| fixture.name.clone())
    }

    fn notify_warning(message: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        window.push_notification(Notification::warning(message.to_string()), cx);
    }

    fn fake_run_active(&self) -> bool {
        let Some(run) = &self.fake_run else {
            return false;
        };
        self.selected_module_argument().as_deref() == Some(run.module.as_str())
            && self.selected_fixture_name().as_deref() == Some(run.fixture.as_str())
    }

    fn start_act_cli(&mut self, action: String, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.fake_run_active() {
            return;
        }
        let Some(module) = self.selected_module_argument() else {
            return;
        };
        let Some(fixture) = self.selected_fixture_name() else {
            return;
        };
        self.start_cli_action(
            CliAction::Act {
                module,
                fixture,
                action,
            },
            window,
            cx,
        );
    }

    fn on_run_fixture(
        &mut self,
        _action: &RunFixture,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.start_fixture_cli(window, cx);
    }

    fn on_test_project(
        &mut self,
        _action: &TestProject,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.start_test_cli(window, cx);
    }

    fn on_build_project(
        &mut self,
        _action: &BuildProject,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.start_build_cli(window, cx);
    }

    fn on_install_project(
        &mut self,
        _action: &InstallProject,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.start_install_cli(window, cx);
    }

    fn start_fixture_cli(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(module) = self.selected_module_argument() else {
            Self::notify_warning("No module selected", window, cx);
            return;
        };
        if self.mode == EditorMode::Visual {
            let screen_id = self
                .visual
                .as_ref()
                .and_then(|visual| visual.document.screens.get(visual.screen))
                .map(|screen| screen.id.clone());
            let Some(screen_id) = screen_id else {
                Self::notify_warning("No screen selected", window, cx);
                return;
            };
            let Some(index) = self.find_fixture_for_screen(&screen_id) else {
                Self::notify_warning("No fixture matches this screen", window, cx);
                return;
            };
            self.fixtures.selected = index;
        }
        let Some(fixture) = self.selected_fixture_name() else {
            Self::notify_warning("No fixture selected", window, cx);
            return;
        };
        self.ensure_source_mode(window, cx);
        self.start_cli_action(CliAction::Run { module, fixture }, window, cx);
    }

    fn start_test_cli(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(module) = self.selected_module_argument() else {
            Self::notify_warning("No module selected", window, cx);
            return;
        };
        self.start_cli_action(CliAction::Test { module }, window, cx);
    }

    fn start_build_cli(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(module) = self.selected_module_argument() else {
            Self::notify_warning("No module selected", window, cx);
            return;
        };
        self.start_cli_action(CliAction::Build { module }, window, cx);
    }

    fn start_install_cli(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(module) = self.selected_module_argument() else {
            Self::notify_warning("No module selected", window, cx);
            return;
        };
        self.start_cli_action(CliAction::Install { module }, window, cx);
    }

    fn start_cli_action(
        &mut self,
        action: CliAction,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.cli_command.is_some() {
            Self::notify_warning("A command is already running", window, cx);
            return;
        }
        if !self.save_selected(cx) {
            window.push_notification(
                Notification::error("Save failed. The command was not started.".to_string()),
                cx,
            );
            return;
        }
        self.cli_command = Some(action.clone());
        cx.notify();
        let root = self.project.root.clone();
        let label = action.label();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { cli::execute(&action, &root) })
                .await;
            let _ = this.update_in(cx, |view, window, cx| {
                let running = view.cli_command.take();
                if let Some(running) = running.as_ref() {
                    match &result {
                        Ok(report) if report.ok => {
                            view.apply_cli_success(running, &report.data);
                        }
                        _ => view.clear_failed_cli(running),
                    }
                }
                cx.notify();
                match result {
                    Ok(report) if report.ok => {
                        window.push_notification(Notification::success(report.message), cx);
                    }
                    Ok(report) => {
                        window.push_notification(Notification::error(report.message), cx);
                    }
                    Err(error) => {
                        window.push_notification(
                            Notification::error(format!("{label}: {error}")),
                            cx,
                        );
                    }
                }
            });
        })
        .detach();
    }

    fn apply_cli_success(&mut self, action: &CliAction, data: &Value) {
        if self.mode != EditorMode::Source {
            return;
        }
        match action {
            CliAction::Run { module, fixture } => {
                if self.selected_module_argument().as_deref() == Some(module.as_str())
                    && self.selected_fixture_name().as_deref() == Some(fixture.as_str())
                {
                    self.fake_run = Some(FakeRunState {
                        module: module.clone(),
                        fixture: fixture.clone(),
                        trace: None,
                    });
                }
            }
            CliAction::Act {
                module,
                fixture,
                action,
            } => {
                if let Some(run) = self.fake_run.as_mut()
                    && run.module == *module
                    && run.fixture == *fixture
                {
                    run.trace =
                        data.pointer("/runs/0/act/result")
                            .cloned()
                            .map(|result| FakeActionTrace {
                                action: action.clone(),
                                result,
                            });
                }
            }
            CliAction::Test { .. }
            | CliAction::Build { .. }
            | CliAction::Install { .. }
            | CliAction::CreateProject { .. } => {}
        }
    }

    fn clear_failed_cli(&mut self, action: &CliAction) {
        match action {
            CliAction::Run { module, fixture } => {
                if self
                    .fake_run
                    .as_ref()
                    .is_some_and(|run| run.module == *module && run.fixture == *fixture)
                {
                    self.fake_run = None;
                }
            }
            CliAction::Act {
                module, fixture, ..
            } => {
                if let Some(run) = self.fake_run.as_mut()
                    && run.module == *module
                    && run.fixture == *fixture
                {
                    run.trace = None;
                }
            }
            CliAction::Test { .. }
            | CliAction::Build { .. }
            | CliAction::Install { .. }
            | CliAction::CreateProject { .. } => {}
        }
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
            .child(self.render_back_button(cx))
            .child(Self::render_app_title())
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
            .child(self.render_mode_button(cx))
            .child(self.render_save_button(cx))
            .child(self.render_command_controls(cx))
            .child(self.theme_button(cx))
            .into_any_element()
    }

    fn render_back_button(&self, cx: &Context<'_, Self>) -> AnyElement {
        let busy = self.cli_command.is_some();
        Button::new("back-to-projects")
            .icon(icons::arrow_left())
            .small()
            .ghost()
            .disabled(busy)
            .tooltip("Projects")
            .accessibility_label("Projects")
            .on_click(cx.listener(|this, _event: &ClickEvent, window, cx| {
                this.request_close_project(window, cx);
            }))
            .into_any_element()
    }

    fn render_app_title() -> AnyElement {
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
            )
            .into_any_element()
    }

    fn render_mode_button(&self, cx: &Context<'_, Self>) -> AnyElement {
        let (icon, tooltip) = match self.mode {
            EditorMode::Source => (icons::pencil_simple(), "Visual editor"),
            EditorMode::Visual => (icons::file_code(), "Source editor"),
        };
        Button::new("editor-mode")
            .icon(icon)
            .small()
            .ghost()
            .tooltip_with_action(tooltip, &ToggleMode, Some(EDITOR_CONTEXT))
            .accessibility_label(tooltip)
            .on_click(cx.listener(|this, _event: &ClickEvent, window, cx| {
                this.toggle_editor_mode(window, cx);
            }))
            .into_any_element()
    }

    fn render_save_button(&self, cx: &Context<'_, Self>) -> AnyElement {
        let dirty = self
            .project
            .modules
            .get(self.selected)
            .is_some_and(ModuleEntry::is_dirty);
        let button = Button::new("save-module")
            .icon(icons::floppy_disk())
            .small()
            .tooltip_with_action("Save", &Save, Some(EDITOR_CONTEXT))
            .accessibility_label("Save")
            .disabled(!dirty)
            .on_click(cx.listener(|this, _event: &ClickEvent, _window, cx| {
                let _ = this.save_selected(cx);
            }));
        if dirty {
            button.primary().into_any_element()
        } else {
            button.ghost().into_any_element()
        }
    }

    fn render_command_controls(&self, cx: &Context<'_, Self>) -> AnyElement {
        let busy = self.cli_command.is_some();
        let run_running = matches!(
            self.cli_command,
            Some(CliAction::Run { .. } | CliAction::Act { .. })
        );
        let test_running = matches!(self.cli_command, Some(CliAction::Test { .. }));
        let build_running = matches!(self.cli_command, Some(CliAction::Build { .. }));
        let install_running = matches!(self.cli_command, Some(CliAction::Install { .. }));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .child(
                Button::new("run-fixture")
                    .icon(icons::pulse())
                    .small()
                    .ghost()
                    .selected(self.fake_run_active())
                    .loading(run_running)
                    .disabled(busy)
                    .tooltip_with_action("Fake run", &RunFixture, Some(EDITOR_CONTEXT))
                    .accessibility_label("Fake run")
                    .on_click(cx.listener(|this, _event: &ClickEvent, window, cx| {
                        this.start_fixture_cli(window, cx);
                    })),
            )
            .child(
                Button::new("test-project")
                    .icon(icons::check_circle())
                    .small()
                    .ghost()
                    .loading(test_running)
                    .disabled(busy)
                    .tooltip_with_action("Test", &TestProject, Some(EDITOR_CONTEXT))
                    .accessibility_label("Test")
                    .on_click(cx.listener(|this, _event: &ClickEvent, window, cx| {
                        this.start_test_cli(window, cx);
                    })),
            )
            .child(
                Button::new("build-project")
                    .icon(icons::cube())
                    .small()
                    .ghost()
                    .loading(build_running)
                    .disabled(busy)
                    .tooltip_with_action("Build", &BuildProject, Some(EDITOR_CONTEXT))
                    .accessibility_label("Build")
                    .on_click(cx.listener(|this, _event: &ClickEvent, window, cx| {
                        this.start_build_cli(window, cx);
                    })),
            )
            .child(
                Button::new("install-project")
                    .icon(icons::phone())
                    .small()
                    .ghost()
                    .loading(install_running)
                    .disabled(busy)
                    .tooltip_with_action("Install", &InstallProject, Some(EDITOR_CONTEXT))
                    .accessibility_label("Install")
                    .on_click(cx.listener(|this, _event: &ClickEvent, window, cx| {
                        this.start_install_cli(window, cx);
                    })),
            )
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
            .small()
            .ghost()
            .tooltip_with_action(
                format!("Theme: {}", self.window_state.theme.label()),
                &ToggleTheme,
                Some(EDITOR_CONTEXT),
            )
            .accessibility_label("Theme")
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
            .into_any_element()
    }

    fn render_editor_panel(&self, cx: &Context<'_, Self>) -> AnyElement {
        let Some(module) = self.project.modules.get(self.selected) else {
            return no_module_panel(self.project.load_error.as_deref());
        };
        if self.mode == EditorMode::Visual {
            return self.render_visual_panel(module, cx);
        }
        let toolbar = self.render_editor_toolbar(module, cx);
        let aria_label = match self.active_file {
            EditorFile::Module => "Module YAML",
            EditorFile::Ui => "Interface XML",
        };
        let editor = div().flex_1().min_h_0().p(px(12.)).child(
            Editor::new(&self.editor)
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

    fn render_visual_panel(&self, module: &ModuleEntry, cx: &Context<'_, Self>) -> AnyElement {
        let Some(visual) = self.visual.as_ref() else {
            return empty_preview(
                icons::pencil_simple(),
                "No interface is loaded for visual editing.",
                theme::fg_dim(),
            );
        };
        let Some(screen) = visual.document.screens.get(visual.screen) else {
            return empty_preview(
                icons::pencil_simple(),
                "Select a screen to edit.",
                theme::fg_dim(),
            );
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::bg_editor()))
            .child(self.render_visual_toolbar(module, cx))
            .child(self.render_visual_inspector(visual, screen, cx))
            .child(self.render_diagnostics(module))
            .into_any_element()
    }

    fn render_visual_toolbar(&self, module: &ModuleEntry, cx: &Context<'_, Self>) -> AnyElement {
        let mut tabs = Vec::new();
        if let Some(visual) = self.visual.as_ref() {
            for (index, screen) in visual.document.screens.iter().enumerate() {
                let label = if screen.title.is_empty() {
                    screen.id.clone()
                } else {
                    screen.title.clone()
                };
                tabs.push(
                    Button::new(("visual-screen", index))
                        .label(label)
                        .small()
                        .ghost()
                        .selected(index == visual.screen)
                        .tooltip(screen.id.clone())
                        .on_click(cx.listener(move |this, _event: &ClickEvent, window, cx| {
                            this.select_visual_screen(index, window, cx);
                        }))
                        .into_any_element(),
                );
            }
        }
        div()
            .flex_none()
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(rgb(theme::line()))
            .child(
                div()
                    .h(px(40.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .child(
                        icons::pencil_simple()
                            .size(px(13.))
                            .text_color(rgb(theme::fg_dim())),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::fg_strong()))
                            .child(module_display_name(module)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .px(px(12.))
                    .py(px(8.))
                    .children(tabs),
            )
            .into_any_element()
    }

    fn render_visual_inspector(
        &self,
        visual: &VisualState,
        screen: &UiScreen,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let subtitle_bound = matches!(screen.subtitle.as_ref(), Some(UiSubtitle::Reference(_)));
        div()
            .id("visual-inspector")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(12.))
            .child(visual_input_group(
                "Title",
                &self.visual_inputs.title,
                "Screen title",
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child(visual_field_label("Subtitle"))
                            .when(subtitle_bound, |this| {
                                this.child(
                                    icons::brackets_curly()
                                        .size(px(10.))
                                        .text_color(rgb(theme::fg_dim())),
                                )
                            }),
                    )
                    .child(
                        Input::new(&self.visual_inputs.subtitle)
                            .small()
                            .w_full()
                            .aria_label("Subtitle"),
                    ),
            )
            .child(self.render_visual_metrics(visual, screen, cx))
            .child(Self::render_visual_layout(screen, cx))
            .child(self.render_visual_actions(visual, screen, cx))
            .into_any_element()
    }

    fn render_visual_layout(screen: &UiScreen, cx: &Context<'_, Self>) -> AnyElement {
        let count = screen.actions.len();
        let choices = [
            (Layout::List, "List", 3_usize),
            (Layout::Grid, "Grid", 6_usize),
            (Layout::Pager, "Pager", 3_usize),
        ];
        let mut buttons = Vec::new();
        for (index, (layout, label, limit)) in choices.into_iter().enumerate() {
            let disabled = count == 0 || count > limit;
            let tooltip = if count == 0 {
                "No actions to lay out".to_string()
            } else {
                format!("{label} supports up to {limit} actions")
            };
            buttons.push(
                Button::new(("visual-layout", index))
                    .label(label)
                    .small()
                    .ghost()
                    .selected(screen.layout == layout)
                    .disabled(disabled)
                    .tooltip(tooltip)
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.set_visual_layout(layout, cx);
                    }))
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(visual_field_label("Layout"))
            .child(div().flex().items_center().gap(px(4.)).children(buttons))
            .into_any_element()
    }

    fn render_visual_metrics(
        &self,
        visual: &VisualState,
        screen: &UiScreen,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let mut rows = Vec::new();
        for (index, metric) in screen.metrics.iter().enumerate() {
            let label = if metric.label.is_empty() {
                metric.id.clone()
            } else {
                metric.label.clone()
            };
            rows.push(
                Button::new(("visual-metric", index))
                    .icon(icons::cube())
                    .label(label)
                    .small()
                    .ghost()
                    .selected(visual.metric == Some(index))
                    .on_click(cx.listener(move |this, _event: &ClickEvent, window, cx| {
                        this.select_visual_metric_index(index, window, cx);
                    }))
                    .into_any_element(),
            );
        }
        let mut children = vec![visual_field_label("Metrics")];
        if rows.is_empty() {
            children.push(visual_hint("No metrics on this screen."));
        } else {
            children.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(rows)
                    .into_any_element(),
            );
        }
        if let Some(metric) = visual.metric.and_then(|index| screen.metrics.get(index)) {
            children.push(self.render_visual_metric_editor(metric, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(children)
            .into_any_element()
    }

    fn render_visual_metric_editor(&self, metric: &UiMetric, cx: &Context<'_, Self>) -> AnyElement {
        let tones = [
            (Tone::Normal, "Normal"),
            (Tone::Ok, "Ok"),
            (Tone::Warn, "Warn"),
            (Tone::Danger, "Danger"),
        ];
        let mut tone_buttons = Vec::new();
        for (index, (tone, label)) in tones.into_iter().enumerate() {
            tone_buttons.push(
                Button::new(("visual-tone", index))
                    .label(label)
                    .small()
                    .ghost()
                    .selected(metric.tone == tone)
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.set_visual_metric_tone(tone, cx);
                    }))
                    .into_any_element(),
            );
        }
        let mut precision_buttons = Vec::new();
        for precision in 0..=2_u8 {
            precision_buttons.push(
                Button::new(("visual-precision", usize::from(precision)))
                    .label(precision.to_string())
                    .small()
                    .ghost()
                    .selected(metric.precision == precision)
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.set_visual_metric_precision(precision, cx);
                    }))
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(visual_input_group(
                "Label",
                &self.visual_inputs.metric_label,
                "Metric label",
            ))
            .child(visual_input_group(
                "Data key",
                &self.visual_inputs.metric_value,
                "Data key",
            ))
            .child(visual_input_group(
                "Unit",
                &self.visual_inputs.metric_unit,
                "Unit",
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(visual_field_label("Tone"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .children(tone_buttons),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(visual_field_label("Precision"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .children(precision_buttons),
                    ),
            )
            .into_any_element()
    }

    fn render_visual_actions(
        &self,
        visual: &VisualState,
        screen: &UiScreen,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let mut rows = Vec::new();
        for (index, action) in screen.actions.iter().enumerate() {
            let label = if action.label.is_empty() {
                action.id.clone()
            } else {
                action.label.clone()
            };
            rows.push(
                Button::new(("visual-action", index))
                    .icon(action_icon(&action.icon))
                    .label(label)
                    .small()
                    .ghost()
                    .selected(visual.action == Some(index))
                    .on_click(cx.listener(move |this, _event: &ClickEvent, window, cx| {
                        this.select_visual_action_index(index, window, cx);
                    }))
                    .into_any_element(),
            );
        }
        let mut children = vec![visual_field_label("Actions")];
        if rows.is_empty() {
            children.push(visual_hint("No actions on this screen."));
        } else {
            children.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(rows)
                    .into_any_element(),
            );
        }
        if let Some(action) = visual.action.and_then(|index| screen.actions.get(index)) {
            children.push(self.render_visual_action_editor(action, cx));
        } else if !screen.actions.is_empty() && visual.metric.is_none() {
            children.push(visual_hint("Select an action to edit its button."));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(children)
            .into_any_element()
    }

    fn render_visual_action_editor(&self, action: &UiAction, cx: &Context<'_, Self>) -> AnyElement {
        let mut icons = Vec::new();
        for (index, (name, label)) in HOST_ICONS.iter().copied().enumerate() {
            icons.push(
                Button::new(("visual-icon", index))
                    .icon(action_icon(name))
                    .small()
                    .ghost()
                    .selected(action.icon == name)
                    .tooltip(label)
                    .accessibility_label(label)
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.set_visual_action_icon(name, cx);
                    }))
                    .into_any_element(),
            );
        }
        let styles = [
            (ActionStyle::Normal, "Normal"),
            (ActionStyle::Primary, "Primary"),
            (ActionStyle::Danger, "Danger"),
        ];
        let mut style_buttons = Vec::new();
        for (index, (style, label)) in styles.into_iter().enumerate() {
            let needs_confirm = style == ActionStyle::Danger && !action.has_confirm();
            let tooltip = if needs_confirm {
                "Danger needs a confirm block in ui.xml".to_string()
            } else {
                label.to_string()
            };
            style_buttons.push(
                Button::new(("visual-style", index))
                    .label(label)
                    .small()
                    .ghost()
                    .selected(action.style == style)
                    .disabled(needs_confirm)
                    .tooltip(tooltip)
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.set_visual_action_style(style, cx);
                    }))
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(visual_input_group(
                "Button text",
                &self.visual_inputs.action_label,
                "Button text",
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(visual_field_label("Icon"))
                    .child(div().flex().flex_wrap().gap(px(4.)).children(icons)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(visual_field_label("Style"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .children(style_buttons),
                    ),
            )
            .child(self.render_visual_action_color(action, cx))
            .into_any_element()
    }

    fn render_visual_action_color(&self, action: &UiAction, cx: &Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(visual_field_label("Color"))
                    .when_some(action.hue, |this, hue| {
                        this.child(div().size(px(12.)).rounded(px(6.)).bg(rgb(hue_color(hue))))
                    })
                    .child(div().flex_1())
                    .child(
                        Button::new("visual-hue-auto")
                            .label("Auto")
                            .small()
                            .ghost()
                            .selected(action.hue.is_none())
                            .on_click(cx.listener(|this, _event: &ClickEvent, window, cx| {
                                this.set_visual_action_hue(None, window, cx);
                            })),
                    ),
            )
            .child(
                Slider::new(&self.visual_inputs.hue_slider)
                    .w_full()
                    .accessibility_label("Action hue"),
            )
            .into_any_element()
    }

    fn render_visual_preview(&self, cx: &Context<'_, Self>) -> AnyElement {
        let Some(visual) = self.visual.as_ref() else {
            return empty_preview(
                icons::pencil_simple(),
                "Select a screen to preview.",
                theme::fg_dim(),
            );
        };
        let Some(screen) = visual.document.screens.get(visual.screen) else {
            return empty_preview(
                icons::pencil_simple(),
                "Select a screen to preview.",
                theme::fg_dim(),
            );
        };
        let weak = cx.weak_entity();
        let on_action: PreviewActionHandler = Rc::new(move |action_id, window, cx| {
            let action_id = action_id.to_string();
            let _ = weak.update(cx, |view, cx| {
                view.select_visual_action(&action_id, window, cx);
            });
        });
        let rendered_view = self.find_fixture_for_screen(&screen.id).and_then(|index| {
            let module = self.project.modules.get(self.selected)?;
            let runner = module.runner.as_ref()?;
            let case = self.fixtures.cases.get(index)?;
            runner
                .render(&case.screen, &case.expected.state)
                .and_then(|result| result.view)
        });
        let preview = match rendered_view {
            Some(view) => phone_preview_interactive(&view, on_action),
            None => ui_screen_preview_interactive(screen, on_action),
        };
        div()
            .id("visual-preview-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(10.))
            .px(px(12.))
            .py(px(12.))
            .child(preview)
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
        let visual_mode = self.mode == EditorMode::Visual;
        let title = if visual_mode { "Design" } else { "Preview" };
        let detail = if visual_mode {
            self.visual_screen_id()
        } else {
            self.fixture_count_label()
        };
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
                            .child(title),
                    ),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(rgb(theme::fg_dim()))
                    .child(detail),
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
            .child(if visual_mode {
                self.render_visual_preview(cx)
            } else {
                self.render_preview_content(cx)
            })
            .into_any_element()
    }

    fn visual_screen_id(&self) -> String {
        self.visual
            .as_ref()
            .and_then(|visual| visual.document.screens.get(visual.screen))
            .map_or_else(String::new, |screen| screen.id.clone())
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
            .child(self.render_preview_body(runner, cx))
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

    fn render_preview_body(&self, runner: &ModuleRunner, cx: &Context<'_, Self>) -> AnyElement {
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
                        if self.fake_run_active() {
                            let weak = cx.weak_entity();
                            let on_action: PreviewActionHandler =
                                Rc::new(move |action_id, window, cx| {
                                    let action_id = action_id.to_string();
                                    let _ = weak.update(cx, |view, cx| {
                                        view.start_act_cli(action_id, window, cx);
                                    });
                                });
                            children.push(phone_preview_interactive(&view, on_action));
                        } else {
                            children.push(phone_preview(&view));
                        }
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
        if self.fake_run_active()
            && let Some(trace) = self.fake_run.as_ref().and_then(|run| run.trace.as_ref())
        {
            children.push(render_fake_trace(trace));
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

impl EditorView {
    fn render_editor_page(&self, cx: &Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .key_context(EDITOR_CONTEXT)
            .on_action(cx.listener(Self::on_save_action))
            .on_action(cx.listener(Self::on_show_yaml))
            .on_action(cx.listener(Self::on_show_xml))
            .on_action(cx.listener(Self::on_previous_module))
            .on_action(cx.listener(Self::on_next_module))
            .on_action(cx.listener(Self::on_toggle_theme))
            .on_action(cx.listener(Self::on_toggle_mode))
            .on_action(cx.listener(Self::on_run_fixture))
            .on_action(cx.listener(Self::on_test_project))
            .on_action(cx.listener(Self::on_build_project))
            .on_action(cx.listener(Self::on_install_project))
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
            .into_any_element()
    }
}

impl Render for EditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if self.project_open {
            self.render_editor_page(cx)
        } else {
            self.render_project_list_page(cx)
        }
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

fn visual_field_label(text: &'static str) -> AnyElement {
    div()
        .text_size(px(10.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::fg_dim()))
        .child(text)
        .into_any_element()
}

fn visual_input_group(
    label: &'static str,
    input: &Entity<InputState>,
    aria_label: &'static str,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(visual_field_label(label))
        .child(Input::new(input).small().w_full().aria_label(aria_label))
        .into_any_element()
}

fn visual_hint(text: &'static str) -> AnyElement {
    div()
        .text_size(px(11.))
        .text_color(rgb(theme::fg_dim()))
        .child(text)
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

fn render_fake_trace(trace: &FakeActionTrace) -> AnyElement {
    let steps = trace
        .result
        .get("steps")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let state = trace
        .result
        .get("state")
        .and_then(Value::as_object)
        .filter(|state| !state.is_empty());
    let count = steps.len();
    let step_label = if count == 1 {
        "1 step".to_string()
    } else {
        format!("{count} steps")
    };
    let mut children = vec![
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                icons::pulse()
                    .size(px(12.))
                    .text_color(rgb(theme::accent())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .text_color(rgb(theme::fg_strong()))
                    .child(trace.action.clone())
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(theme::fg_dim()))
                            .child(step_label),
                    ),
            )
            .into_any_element(),
    ];
    for step in &steps {
        let op = step.get("op").and_then(Value::as_str).unwrap_or("step");
        children.push(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(step_icon(op).size(px(10.)).text_color(rgb(theme::accent())))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(theme::fg_dim()))
                        .child(step_summary(step)),
                )
                .into_any_element(),
        );
    }
    if let Some(state) = state {
        children.push(state_block(state));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .rounded(px(8.))
        .bg(rgb(theme::bg_raised()))
        .border_1()
        .border_color(rgb(theme::line_strong()))
        .p(px(10.))
        .children(children)
        .into_any_element()
}

fn step_icon(op: &str) -> Icon {
    match op {
        "wait" | "waitFor" => icons::eye(),
        "back" => icons::arrow_left(),
        "call" => icons::phone(),
        "openUri" => icons::chat_circle(),
        "scroll" => icons::stack(),
        _ => icons::pulse(),
    }
}

fn step_summary(step: &Value) -> String {
    let op = step.get("op").and_then(Value::as_str).unwrap_or("step");
    match op {
        "click" | "tap" | "waitFor" => selector_summary(step.get("select"))
            .map_or_else(|| op.to_string(), |target| format!("{op} {target}")),
        "scroll" => {
            let direction = step
                .get("direction")
                .and_then(Value::as_str)
                .unwrap_or("down");
            selector_summary(step.get("select")).map_or_else(
                || format!("scroll {direction}"),
                |target| format!("scroll {direction} {target}"),
            )
        }
        "wait" => {
            let ms = step.get("ms").and_then(Value::as_u64).unwrap_or_default();
            format!("wait {ms}ms")
        }
        "call" => {
            let number = step
                .get("number")
                .and_then(Value::as_str)
                .unwrap_or_default();
            format!("call {number}")
        }
        "openUri" => {
            let uri = step.get("uri").and_then(Value::as_str).unwrap_or_default();
            format!("open {uri}")
        }
        "back" => "back".to_string(),
        _ => op.to_string(),
    }
}

fn selector_summary(selector: Option<&Value>) -> Option<String> {
    let selector = selector?.as_object()?;
    for key in [
        "text",
        "textContains",
        "desc",
        "descContains",
        "viewId",
        "cls",
    ] {
        if let Some(value) = selector.get(key).and_then(Value::as_str) {
            return Some(format!("{key}={value}"));
        }
    }
    None
}
