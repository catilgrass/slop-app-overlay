//! Project list persistence and the startup project picker.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, PathPromptOptions, StatefulInteractiveElement as _, Styled as _, Window,
    div, px, radians, rgb,
};
use gpui_component::WindowExt as _;
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::notification::Notification;
use gpui_component::{Disableable as _, Sizable as _};
use serde::{Deserialize, Serialize};

use super::{EditorFile, EditorMode, EditorView};
use crate::cli;
use crate::project::{FixtureState, ModuleEntry, Project, discover_root};
use crate::state;
use crate::{EDITOR_CONTEXT, icons, theme};

const PROJECT_LIST_DIRECTORY: [&str; 2] = [".config", "sovl"];
const PROJECT_LIST_FILE: &str = "editor.projects.yaml";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct ProjectRecord {
    path: PathBuf,
}

impl ProjectRecord {
    fn display_name(&self) -> String {
        self.path.file_name().map_or_else(
            || self.path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct ProjectListFile {
    projects: Vec<ProjectRecord>,
}

/// A project list operation that keeps the list controls busy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ProjectTask {
    /// Waiting for the folder picker for a new project.
    PickCreate,
    /// Waiting for the folder picker for an existing project.
    PickImport,
    /// Creating a project through the CLI.
    Create,
    /// Deleting the project folder for one record.
    Delete(PathBuf),
}

#[derive(Default)]
pub(super) struct ProjectList {
    file: Option<PathBuf>,
    projects: Vec<ProjectRecord>,
    load_error: Option<String>,
}

impl ProjectList {
    pub(super) fn load() -> Self {
        let Some(home) = state::home_dir() else {
            return Self {
                file: None,
                projects: Vec::new(),
                load_error: Some(
                    "Cannot determine the home directory for the project list.".to_string(),
                ),
            };
        };
        Self::load_from(project_list_path_for_home(&home))
    }

    fn load_from(file: PathBuf) -> Self {
        match fs::read_to_string(&file) {
            Ok(text) if text.trim().is_empty() => Self::empty(file),
            Ok(text) => match serde_yaml::from_str::<ProjectListFile>(&text) {
                Ok(loaded) => Self {
                    file: Some(file),
                    projects: loaded.projects,
                    load_error: None,
                },
                Err(error) => {
                    let message = format!(
                        "Cannot parse the project list at {}: {error}",
                        file.display()
                    );
                    Self::with_error(file, message)
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::empty(file),
            Err(error) => {
                let message = format!(
                    "Cannot read the project list at {}: {error}",
                    file.display()
                );
                Self::with_error(file, message)
            }
        }
    }

    const fn empty(file: PathBuf) -> Self {
        Self {
            file: Some(file),
            projects: Vec::new(),
            load_error: None,
        }
    }

    const fn with_error(file: PathBuf, message: String) -> Self {
        Self {
            file: Some(file),
            projects: Vec::new(),
            load_error: Some(message),
        }
    }

    fn projects(&self) -> &[ProjectRecord] {
        &self.projects
    }

    fn load_error(&self) -> Option<&str> {
        self.load_error.as_deref()
    }

    fn add(&mut self, path: PathBuf) -> Result<(), String> {
        if self.projects.iter().any(|record| record.path == path) {
            return Err(format!(
                "Project is already in the list: {}",
                path.display()
            ));
        }
        let mut projects = self.projects.clone();
        projects.push(ProjectRecord { path });
        self.replace(projects)
    }

    fn remove(&mut self, path: &Path) -> Result<(), String> {
        let mut projects = self.projects.clone();
        let before = projects.len();
        projects.retain(|record| record.path != path);
        if projects.len() == before {
            return Err(format!("Project is not in the list: {}", path.display()));
        }
        self.replace(projects)
    }

    fn replace(&mut self, projects: Vec<ProjectRecord>) -> Result<(), String> {
        if self.load_error.is_some() {
            return Err("The project list could not be loaded, so it was not changed.".to_string());
        }
        let Some(file) = self.file.clone() else {
            return Err("Cannot determine where to store the project list.".to_string());
        };
        write_project_list(&file, &projects)?;
        self.projects = projects;
        Ok(())
    }
}

fn project_list_path_for_home(home: &Path) -> PathBuf {
    home.join(PROJECT_LIST_DIRECTORY[0])
        .join(PROJECT_LIST_DIRECTORY[1])
        .join(PROJECT_LIST_FILE)
}

fn write_project_list(file: &Path, projects: &[ProjectRecord]) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "Cannot create the project list directory {}: {error}",
                parent.display()
            )
        })?;
    }
    let text = serde_yaml::to_string(&ProjectListFile {
        projects: projects.to_vec(),
    })
    .map_err(|error| format!("Cannot encode the project list: {error}"))?;
    let Some(name) = file.file_name() else {
        return Err(format!("{} has no file name", file.display()));
    };
    let mut temporary_name = name.to_os_string();
    temporary_name.push(".writing");
    let temporary = file.with_file_name(temporary_name);
    fs::write(&temporary, text.as_bytes()).map_err(|error| {
        format!(
            "Cannot write the project list at {}: {error}",
            temporary.display()
        )
    })?;
    if let Err(error) = fs::rename(&temporary, file) {
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "Cannot replace the project list at {}: {error}",
            file.display()
        ));
    }
    Ok(())
}

fn resolve_import_root(path: &Path) -> Result<PathBuf, String> {
    let canonical = fs::canonicalize(path)
        .map_err(|error| format!("Cannot open {}: {error}", path.display()))?;
    if !canonical.is_dir() {
        return Err(format!("Not a directory: {}", canonical.display()));
    }
    let root = discover_root(&canonical);
    if !root.join("modules").is_dir() {
        return Err(format!(
            "No project was found at or above {}.",
            canonical.display()
        ));
    }
    Ok(root)
}

fn validate_delete_target(path: &Path, home: Option<&Path>) -> Result<PathBuf, String> {
    let canonical = fs::canonicalize(path)
        .map_err(|error| format!("Cannot open {}: {error}", path.display()))?;
    if !canonical.is_dir() {
        return Err(format!("Not a directory: {}", canonical.display()));
    }
    if canonical.parent().is_none() {
        return Err("Refusing to delete a filesystem root.".to_string());
    }
    let Some(home) = home else {
        return Err("Cannot determine the home directory to check deletion safety.".to_string());
    };
    let home = fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    if canonical == home || home.starts_with(&canonical) {
        return Err("Refusing to delete the home directory or one of its parents.".to_string());
    }
    Ok(canonical)
}

fn remove_project_directory(path: &Path) -> Result<(), String> {
    fs::remove_dir_all(path).map_err(|error| format!("Cannot delete {}: {error}", path.display()))
}

impl EditorView {
    pub(super) fn render_project_list_page(&self, cx: &Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .key_context(EDITOR_CONTEXT)
            .on_action(cx.listener(Self::on_toggle_theme))
            .bg(rgb(theme::bg_editor()))
            .text_color(rgb(theme::fg()))
            .font_family("Noto Sans")
            .text_size(px(13.))
            .child(self.render_project_list_header(cx))
            .child(self.render_project_list_body(cx))
            .into_any_element()
    }

    fn render_project_list_header(&self, cx: &Context<'_, Self>) -> AnyElement {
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
            .child(Self::render_app_title())
            .child(div().flex_1())
            .child(self.theme_button(cx))
            .into_any_element()
    }

    fn render_project_list_body(&self, cx: &Context<'_, Self>) -> AnyElement {
        let error = self.project_list.load_error().map(str::to_string);
        let projects_empty = self.project_list.projects().is_empty();
        let mut content = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .w_full()
            .max_w(px(840.))
            .mx_auto()
            .px(px(24.))
            .py(px(28.))
            .child(self.render_project_list_heading(cx));
        if let Some(error) = error {
            content = content.child(Self::render_project_list_error(&error));
        } else if projects_empty {
            content = content.child(Self::render_project_list_empty());
        } else {
            let rows = self
                .project_list
                .projects()
                .iter()
                .enumerate()
                .map(|(index, record)| self.render_project_row(index, record, cx))
                .collect::<Vec<_>>();
            content = content.child(div().flex().flex_col().gap(px(6.)).children(rows));
        }
        div()
            .id("project-list-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .child(content)
            .into_any_element()
    }

    fn render_project_list_heading(&self, cx: &Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::fg_strong()))
                    .child("Projects"),
            )
            .child(div().flex_1())
            .child(self.render_create_project_button(cx))
            .child(self.render_import_project_button(cx))
            .into_any_element()
    }

    fn render_project_list_error(error: &str) -> AnyElement {
        div()
            .flex()
            .items_start()
            .gap(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(theme::error()))
            .bg(rgb(theme::bg_raised()))
            .px(px(10.))
            .py(px(8.))
            .child(
                icons::warning_circle()
                    .size(px(14.))
                    .text_color(rgb(theme::error())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(12.))
                    .text_color(rgb(theme::error()))
                    .child(error.to_string()),
            )
            .into_any_element()
    }

    fn render_project_list_empty() -> AnyElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .py(px(110.))
            .child(
                icons::folder_open()
                    .size(px(30.))
                    .text_color(rgb(theme::fg_dim())),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(theme::fg_dim()))
                    .child("No projects yet."),
            )
            .into_any_element()
    }

    fn render_create_project_button(&self, cx: &Context<'_, Self>) -> AnyElement {
        let disabled = self.project_list_locked();
        let loading = matches!(
            self.project_task.as_ref(),
            Some(ProjectTask::PickCreate | ProjectTask::Create)
        );
        Button::new("create-project")
            .icon(icons::plus())
            .label("Create project")
            .small()
            .primary()
            .loading(loading)
            .disabled(disabled)
            .tooltip("Choose an empty folder to initialize as a project")
            .accessibility_label("Create project")
            .on_click(cx.listener(|this, _event: &ClickEvent, window, cx| {
                this.start_projects_picker(ProjectTask::PickCreate, window, cx);
            }))
            .into_any_element()
    }

    fn render_import_project_button(&self, cx: &Context<'_, Self>) -> AnyElement {
        let disabled = self.project_list_locked();
        let loading = matches!(self.project_task.as_ref(), Some(ProjectTask::PickImport));
        Button::new("import-project")
            .icon(icons::folder_open())
            .label("Import project")
            .small()
            .ghost()
            .loading(loading)
            .disabled(disabled)
            .tooltip("Add an existing project folder")
            .accessibility_label("Import project")
            .on_click(cx.listener(|this, _event: &ClickEvent, window, cx| {
                this.start_projects_picker(ProjectTask::PickImport, window, cx);
            }))
            .into_any_element()
    }

    fn render_project_row(
        &self,
        index: usize,
        record: &ProjectRecord,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let disabled = self.project_list_locked();
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(theme::line()))
            .bg(rgb(theme::bg_raised()))
            .pr(px(6.))
            .child(Self::render_project_open_area(index, record, cx, disabled))
            .child(Self::render_project_remove_button(
                index, record, cx, disabled,
            ))
            .child(self.render_project_delete_button(index, record, cx, disabled))
            .into_any_element()
    }

    fn render_project_open_area(
        index: usize,
        record: &ProjectRecord,
        cx: &Context<'_, Self>,
        disabled: bool,
    ) -> AnyElement {
        let modules_available = record.path.join("modules").is_dir();
        let open_path = record.path.clone();
        div()
            .id(("project-open", index))
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(10.))
            .rounded(px(5.))
            .px(px(8.))
            .py(px(6.))
            .when(!disabled, |this| {
                this.cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::bg_hover())))
                    .on_click(cx.listener(move |this, _event: &ClickEvent, window, cx| {
                        this.open_project_from_list(open_path.clone(), window, cx);
                    }))
            })
            .child(
                icons::folder_open()
                    .size(px(16.))
                    .text_color(rgb(if modules_available {
                        theme::accent()
                    } else {
                        theme::warning()
                    })),
            )
            .child(Self::render_project_open_text(record))
            .child(
                icons::arrow_left()
                    .size(px(12.))
                    .rotate(radians(std::f32::consts::PI))
                    .text_color(rgb(theme::fg_dim())),
            )
            .into_any_element()
    }

    fn render_project_open_text(record: &ProjectRecord) -> AnyElement {
        let folder_available = record.path.is_dir();
        let modules_available = record.path.join("modules").is_dir();
        let missing_label = (!folder_available)
            .then_some("Missing")
            .or_else(|| (!modules_available).then_some("No modules"));
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::fg_strong()))
                            .child(record.display_name()),
                    )
                    .when_some(missing_label, |this, label| {
                        this.child(
                            div()
                                .flex_none()
                                .text_size(px(10.))
                                .text_color(rgb(if folder_available {
                                    theme::warning()
                                } else {
                                    theme::error()
                                }))
                                .child(label),
                        )
                    }),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(rgb(theme::fg_dim()))
                    .child(record.path.display().to_string()),
            )
            .into_any_element()
    }

    fn render_project_remove_button(
        index: usize,
        record: &ProjectRecord,
        cx: &Context<'_, Self>,
        disabled: bool,
    ) -> AnyElement {
        let remove_path = record.path.clone();
        Button::new(("remove-project", index))
            .icon(icons::x())
            .small()
            .ghost()
            .disabled(disabled)
            .tooltip("Remove from list")
            .accessibility_label("Remove from list")
            .on_click(cx.listener(move |this, _event: &ClickEvent, window, cx| {
                this.remove_project_record(&remove_path, window, cx);
            }))
            .into_any_element()
    }

    fn render_project_delete_button(
        &self,
        index: usize,
        record: &ProjectRecord,
        cx: &Context<'_, Self>,
        disabled: bool,
    ) -> AnyElement {
        let folder_available = record.path.is_dir();
        let deleting = matches!(
            self.project_task.as_ref(),
            Some(ProjectTask::Delete(path)) if path == &record.path
        );
        let delete_path = record.path.clone();
        Button::new(("delete-project", index))
            .icon(icons::trash().text_color(rgb(theme::error())))
            .small()
            .ghost()
            .loading(deleting)
            .disabled(disabled || !folder_available)
            .tooltip("Delete project files")
            .accessibility_label("Delete project files")
            .on_click(cx.listener(move |this, _event: &ClickEvent, window, cx| {
                this.confirm_delete_project(delete_path.clone(), window, cx);
            }))
            .into_any_element()
    }

    fn project_list_locked(&self) -> bool {
        self.project_task.is_some() || self.project_list.load_error().is_some()
    }

    fn start_projects_picker(
        &mut self,
        task: ProjectTask,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.project_list_locked() {
            return;
        }
        let prompt = match task {
            ProjectTask::PickCreate => "Initialize",
            ProjectTask::PickImport => "Import",
            _ => return,
        };
        self.project_task = Some(task.clone());
        cx.notify();
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let outcome = match receiver.await {
                Ok(Ok(Some(paths))) => Ok(paths.into_iter().next()),
                Ok(Ok(None)) => Ok(None),
                Ok(Err(error)) => Err(format!("{error}")),
                Err(error) => Err(format!("{error}")),
            };
            let _ = this.update_in(cx, |view, window, cx| {
                view.finish_projects_picker(&task, outcome, window, cx);
            });
        })
        .detach();
    }

    fn finish_projects_picker(
        &mut self,
        task: &ProjectTask,
        outcome: Result<Option<PathBuf>, String>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match outcome {
            Ok(None) => {
                self.project_task = None;
                cx.notify();
            }
            Err(error) => {
                self.project_task = None;
                window.push_notification(Notification::error(format!("File picker: {error}")), cx);
                cx.notify();
            }
            Ok(Some(path)) => match task {
                ProjectTask::PickCreate => self.start_create_project(path, window, cx),
                ProjectTask::PickImport => self.import_project_path(&path, window, cx),
                _ => {
                    self.project_task = None;
                    cx.notify();
                }
            },
        }
    }

    fn start_create_project(&mut self, path: PathBuf, window: &Window, cx: &mut Context<'_, Self>) {
        self.project_task = Some(ProjectTask::Create);
        cx.notify();
        let selected = path.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { cli::create_project(&selected) })
                .await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.finish_create_project(path, result, window, cx);
            });
        })
        .detach();
    }

    fn finish_create_project(
        &mut self,
        path: PathBuf,
        result: Result<cli::CliReport, String>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.project_task = None;
        match result {
            Ok(report) if report.ok => {
                let root = fs::canonicalize(&path).unwrap_or(path);
                match self.project_list.add(root) {
                    Ok(()) => {
                        window.push_notification(Notification::success("Project created."), cx);
                    }
                    Err(error) => {
                        window.push_notification(
                            Notification::error(format!(
                                "Project created, but it could not be added to the list: {error}"
                            )),
                            cx,
                        );
                    }
                }
            }
            Ok(report) => {
                window.push_notification(
                    Notification::error(format!("Create project: {}", report.message)),
                    cx,
                );
            }
            Err(error) => {
                window
                    .push_notification(Notification::error(format!("Create project: {error}")), cx);
            }
        }
        cx.notify();
    }

    fn import_project_path(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let result = resolve_import_root(path).and_then(|root| {
            self.project_list.add(root.clone())?;
            Ok(root)
        });
        self.project_task = None;
        match result {
            Ok(_) => {
                window.push_notification(Notification::success("Project imported."), cx);
            }
            Err(error) => {
                window
                    .push_notification(Notification::error(format!("Import project: {error}")), cx);
            }
        }
        cx.notify();
    }

    fn open_project_from_list(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.project_open
            || self.project_task.is_some()
            || self.project_list.load_error().is_some()
        {
            return;
        }
        if !path.is_dir() {
            window.push_notification(
                Notification::error(format!("Project folder does not exist: {}", path.display())),
                cx,
            );
            return;
        }
        if !path.join("modules").is_dir() {
            window.push_notification(
                Notification::error(format!(
                    "Project folder has no modules directory: {}",
                    path.display()
                )),
                cx,
            );
            return;
        }
        let project = Project::load(path);
        let has_module = !project.modules.is_empty();
        let source = project.modules.first().map(|module| module.source.clone());
        let fixtures = FixtureState::load(
            &project.root,
            project
                .modules
                .first()
                .and_then(|module| module.summary.as_ref()),
        );
        self.project = project;
        self.selected = 0;
        self.active_file = EditorFile::Module;
        self.fixtures = fixtures;
        self.cli_command = None;
        self.fake_run = None;
        self.visual = None;
        self.status = None;
        self.mode = EditorMode::Source;
        self.project_open = true;
        self.editor.update(cx, |state, cx| {
            state.set_highlighter(EditorFile::Module.language(), cx);
            if let Some(source) = source {
                state.set_value(source, window, cx);
                state.focus(window, cx);
            } else {
                state.set_value(String::new(), window, cx);
            }
        });
        if self.load_visual_state(window, cx).is_ok() {
            self.mode = EditorMode::Visual;
            self.focus_visual_title(window, cx);
        } else if !has_module {
            window.blur(cx);
        }
        cx.notify();
    }

    fn remove_project_record(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.project_list_locked() {
            return;
        }
        match self.project_list.remove(path) {
            Ok(()) => {
                window.push_notification(Notification::success("Removed from list."), cx);
            }
            Err(error) => {
                window
                    .push_notification(Notification::error(format!("Remove project: {error}")), cx);
            }
        }
        cx.notify();
    }

    fn confirm_delete_project(
        &self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.project_list_locked() {
            return;
        }
        let home = state::home_dir();
        let target = match validate_delete_target(&path, home.as_deref()) {
            Ok(target) => target,
            Err(error) => {
                window.push_notification(
                    Notification::error(format!("Delete project files: {error}")),
                    cx,
                );
                return;
            }
        };
        let weak = cx.weak_entity();
        window.open_alert_dialog(cx, move |alert, _window, _cx| {
            let weak = weak.clone();
            let record_path = path.clone();
            let target = target.clone();
            let description = format!(
                "This permanently deletes {} and all files in it. This cannot be undone.",
                target.display()
            );
            alert
                .icon(
                    icons::warning_circle()
                        .size(px(18.))
                        .text_color(rgb(theme::error())),
                )
                .title("Delete project files?")
                .description(description)
                .confirm()
                .ok_text("Delete files")
                .ok_variant(ButtonVariant::Danger)
                .cancel_text("Cancel")
                .on_ok(move |_event, window, cx| {
                    let record_path = record_path.clone();
                    let target = target.clone();
                    let _ = weak.update(cx, |view, cx| {
                        view.start_delete_project(record_path, target, window, cx);
                    });
                    true
                })
        });
    }

    fn start_delete_project(
        &mut self,
        record_path: PathBuf,
        target: PathBuf,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.project_task.is_some() {
            return;
        }
        self.project_task = Some(ProjectTask::Delete(record_path.clone()));
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { remove_project_directory(&target) })
                .await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.finish_delete_project(&record_path, result, window, cx);
            });
        })
        .detach();
    }

    fn finish_delete_project(
        &mut self,
        record_path: &Path,
        result: Result<(), String>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.project_task = None;
        match result {
            Ok(()) => match self.project_list.remove(record_path) {
                Ok(()) => {
                    window.push_notification(Notification::success("Deleted project files."), cx);
                }
                Err(error) => {
                    window.push_notification(
                        Notification::error(format!(
                            "Project files were deleted, but the list could not be updated: {error}"
                        )),
                        cx,
                    );
                }
            },
            Err(error) => {
                window.push_notification(
                    Notification::error(format!("Delete project files: {error}")),
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub(super) fn request_close_project(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.cli_command.is_some() {
            Self::notify_warning("Wait for the running command to finish", window, cx);
            return;
        }
        if !self.project.modules.iter().any(ModuleEntry::is_dirty) {
            self.close_project(window, cx);
            return;
        }
        let weak = cx.weak_entity();
        window.open_alert_dialog(cx, move |alert, _window, _cx| {
            let weak = weak.clone();
            alert
                .icon(
                    icons::warning_circle()
                        .size(px(18.))
                        .text_color(rgb(theme::warning())),
                )
                .title("Leave project?")
                .description("Unsaved changes will be discarded.")
                .confirm()
                .ok_text("Discard changes")
                .ok_variant(ButtonVariant::Danger)
                .cancel_text("Cancel")
                .on_ok(move |_event, window, cx| {
                    let _ = weak.update(cx, |view, cx| {
                        view.close_project(window, cx);
                    });
                    true
                })
        });
    }

    fn close_project(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.cli_command.is_some() {
            return;
        }
        self.project_open = false;
        self.project = Project::empty();
        self.selected = 0;
        self.active_file = EditorFile::Module;
        self.fixtures = FixtureState::default();
        self.fake_run = None;
        self.visual = None;
        self.status = None;
        self.mode = EditorMode::Source;
        self.editor.update(cx, |state, cx| {
            state.set_highlighter(EditorFile::Module.language(), cx);
            state.set_value(String::new(), window, cx);
        });
        window.blur(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ProjectList, ProjectRecord, project_list_path_for_home, remove_project_directory,
        resolve_import_root, validate_delete_target,
    };
    use std::fs;
    use std::path::{Path, PathBuf};
    use tempfile::tempdir;

    #[test]
    fn config_path_lives_under_the_sovl_directory() {
        assert_eq!(
            project_list_path_for_home(Path::new("/home/example")),
            Path::new("/home/example/.config/sovl/editor.projects.yaml")
        );
    }

    #[test]
    fn project_list_round_trips_records() {
        // UNWRAP: the test needs a writable temporary directory.
        let root = tempdir().expect("temp dir");
        let file = root.path().join("editor.projects.yaml");
        let one = root.path().join("one");
        let two = root.path().join("two");
        // UNWRAP: the test needs the first project directory to exist.
        fs::create_dir_all(&one).expect("project directory");
        let mut list = ProjectList::load_from(file.clone());
        assert!(list.load_error().is_none());
        assert_eq!(list.projects(), []);
        // UNWRAP: this test writes records into its own temporary file.
        list.add(one.clone()).expect("adds first record");
        // UNWRAP: this test writes records into its own temporary file.
        list.add(two.clone()).expect("adds second record");
        let loaded = ProjectList::load_from(file.clone());
        assert!(loaded.load_error().is_none());
        assert_eq!(
            loaded.projects(),
            &[ProjectRecord { path: one }, ProjectRecord { path: two }]
        );
        // UNWRAP: the project list was just saved to this temporary path.
        let text = fs::read_to_string(file).expect("reads saved list");
        assert!(text.contains("projects:"));
        assert!(text.contains("path:"));
        // UNWRAP: duplicate detection runs before file IO.
        assert!(list.add(loaded.projects()[0].path.clone()).is_err());
    }

    #[test]
    fn invalid_project_list_is_not_overwritten() {
        // UNWRAP: the test needs a writable temporary directory.
        let root = tempdir().expect("temp dir");
        let file = root.path().join("editor.projects.yaml");
        // UNWRAP: the test writes a malformed list to its own temporary file.
        fs::write(&file, "projects: [").expect("writes malformed list");
        let mut list = ProjectList::load_from(file.clone());
        assert!(list.load_error().is_some());
        // UNWRAP: this path needs no file to be present for the duplicate check.
        let result = list.add(root.path().join("project"));
        assert!(result.is_err());
        // UNWRAP: the config file is still the malformed content written above.
        assert_eq!(
            fs::read_to_string(file).expect("reads malformed list"),
            "projects: ["
        );
    }

    #[test]
    fn removing_a_record_keeps_project_files() {
        // UNWRAP: the test needs a writable temporary directory.
        let root = tempdir().expect("temp dir");
        // UNWRAP: the test needs a project folder to keep after removing its record.
        let project = root.path().join("project");
        // UNWRAP: the test creates its own project folder.
        fs::create_dir_all(project.join("modules")).expect("project folder");
        let file = root.path().join("editor.projects.yaml");
        let mut list = ProjectList::load_from(file);
        // UNWRAP: this test writes records into its own temporary file.
        list.add(project.clone()).expect("adds record");
        // UNWRAP: removing an existing record must update the temporary file.
        list.remove(&project).expect("removes record");
        assert!(project.is_dir());
        assert_eq!(list.projects(), []);
    }

    #[test]
    fn import_resolves_the_project_root() {
        // UNWRAP: the test needs a writable temporary directory.
        let root = tempdir().expect("temp dir");
        let project = root.path().join("project");
        let nested = project.join("modules").join("sample");
        // UNWRAP: the test creates the directory structure it imports.
        fs::create_dir_all(&nested).expect("project directories");
        // UNWRAP: the nested import path exists.
        let found = resolve_import_root(&nested).expect("resolves project root");
        // UNWRAP: the nested directory was created under this temporary root.
        assert_eq!(
            found,
            fs::canonicalize(&project).expect("canonical project")
        );
        // A temporary directory may live inside a checkout. Import should then
        // resolve the nearest enclosing project instead of rejecting the path.
        let outside = root.path();
        match outside
            .ancestors()
            .find(|directory| directory.join("modules").is_dir())
        {
            Some(enclosing) => {
                // UNWRAP: an enclosing project is a valid import root.
                let found = resolve_import_root(outside).expect("resolves enclosing project");
                // UNWRAP: the enclosing directory exists for this assertion.
                assert_eq!(
                    found,
                    fs::canonicalize(enclosing).expect("canonical enclosing project")
                );
            }
            None => assert!(resolve_import_root(outside).is_err()),
        }
    }

    #[test]
    fn delete_requires_a_safe_target() {
        // UNWRAP: the test needs a writable temporary directory.
        let root = tempdir().expect("temp dir");
        let home = root.path().join("home");
        let project = home.join("project");
        // UNWRAP: the test creates a fake home and project under the temporary directory.
        fs::create_dir_all(&project).expect("project directories");
        // UNWRAP: deleting a project below home is allowed by the guard.
        let target = validate_delete_target(&project, Some(&home)).expect("safe project target");
        // UNWRAP: the project directory still exists before the delete helper runs.
        remove_project_directory(&target).expect("removes project directory");
        assert!(!project.exists());
        assert!(validate_delete_target(&home, Some(&home)).is_err());
        assert!(validate_delete_target(root.path(), Some(&home)).is_err());
        assert!(validate_delete_target(Path::new("/"), Some(&home)).is_err());
    }

    #[test]
    fn project_record_name_comes_from_the_path() {
        let record = ProjectRecord {
            path: PathBuf::from("/workspace/slop"),
        };
        assert_eq!(record.display_name(), "slop");
    }
}
