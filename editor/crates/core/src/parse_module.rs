//! YAML parsing and validation for module documents.

use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::diagnostic::{Diagnostics, ModuleParseResult};
use crate::protocol::{
    ActionDefinition, ActionStyle, ConfirmDefinition, DEFAULT_WAIT_FOR_MS, Layout, LiteralValue,
    MAX_ACTION_LABEL_CHARS, MAX_GRID_ACTIONS, MAX_LIST_ACTIONS, MAX_METRICS,
    MAX_MODULE_CODE_POINTS, MAX_SELECTOR_DEPTH, MAX_STATE_BYTES, MAX_STEPS, MAX_SUBTITLE_CHARS,
    MAX_TITLE_CHARS, MAX_WAIT_FOR_MS, MAX_WAIT_MS, MetricDefinition, ModuleDefinition,
    PROTOCOL_API, ParseMode, ProgressDefinition, SUPPORTED_ICONS, ScreenDefinition, ScreenMatch,
    ScrollDirection, Selector, State, Step, TapPoint, Tone, ValueSource, ViewDefinition,
    state_bytes,
};

const MODULE_KEYS: [&str; 9] = [
    "id",
    "name",
    "version",
    "api",
    "packages",
    "author",
    "license",
    "description",
    "screens",
];
const SCREEN_KEYS: [&str; 4] = ["id", "match", "whenState", "view"];
const MATCH_KEYS: [&str; 10] = [
    "text",
    "textContains",
    "desc",
    "descContains",
    "viewId",
    "cls",
    "clickable",
    "notTextContains",
    "allTextContains",
    "anyTextContains",
];
const SELECTOR_KEYS: [&str; 13] = [
    "text",
    "textContains",
    "notTextContains",
    "desc",
    "descContains",
    "viewId",
    "cls",
    "clickable",
    "enabled",
    "parent",
    "within",
    "cardWith",
    "index",
];
const VIEW_KEYS: [&str; 5] = ["title", "subtitle", "metrics", "actions", "layout"];
const METRIC_KEYS: [&str; 7] = [
    "id",
    "label",
    "value",
    "unit",
    "precision",
    "tone",
    "progress",
];
const PROGRESS_KEYS: [&str; 2] = ["current", "total"];
const EXTRACT_KEYS: [&str; 2] = ["select", "parse"];
const ACTION_KEYS: [&str; 7] = ["id", "label", "icon", "style", "confirm", "steps", "state"];
const CONFIRM_KEYS: [&str; 4] = ["title", "body", "ok", "cancel"];

/// Summary of a parsed module for listings and the CLI report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleSummary {
    /// Module identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Module version declared in the file.
    pub version: String,
    /// Protocol version declared in the file.
    pub api: i32,
    /// Packages whose windows the module handles.
    pub packages: Vec<String>,
    /// Declared author.
    pub author: String,
    /// Declared license.
    pub license: String,
    /// Declared description.
    pub description: String,
    /// Screen identifiers in match order.
    pub screens: Vec<String>,
    /// Total actions declared across all screen views.
    pub action_count: usize,
}

impl ModuleDefinition {
    /// Returns the summary used by listings and the CLI report.
    #[must_use]
    pub fn summary(&self) -> ModuleSummary {
        let action_count = self
            .screens
            .iter()
            .filter_map(|screen| screen.view.as_ref())
            .map(|view| view.actions.len())
            .sum();
        ModuleSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            version: self.version.clone(),
            api: self.api,
            packages: self.packages.clone(),
            author: self.author.clone(),
            license: self.license.clone(),
            description: self.description.clone(),
            screens: self
                .screens
                .iter()
                .map(|screen| screen.id.clone())
                .collect(),
            action_count,
        }
    }
}

/// Parses and validates a module document.
///
/// The result contains every error and warning found. `module` is present
/// only when no errors were recorded.
#[must_use]
pub fn parse_module(yaml: &str) -> ModuleParseResult {
    let mut diagnostics = Diagnostics::default();
    let root = load_document(yaml, &mut diagnostics);
    let built = root.map(|root| {
        Parser {
            diagnostics: &mut diagnostics,
        }
        .build(&root)
    });
    let errors = diagnostics.errors;
    let warnings = diagnostics.warnings;
    let module = if errors.is_empty() { built } else { None };
    ModuleParseResult {
        module,
        errors,
        warnings,
    }
}

fn load_document(yaml: &str, diagnostics: &mut Diagnostics) -> Option<Map<String, Value>> {
    if yaml.trim().is_empty() {
        diagnostics.error("", "module file is empty");
        return None;
    }
    if yaml.chars().count() > MAX_MODULE_CODE_POINTS {
        diagnostics.error(
            "",
            format!("module file is larger than {MAX_MODULE_CODE_POINTS} characters"),
        );
        return None;
    }
    let value: Value = match serde_yaml::from_str(yaml) {
        Ok(value) => value,
        Err(error) => {
            diagnostics.error("", format!("invalid YAML: {error}"));
            return None;
        }
    };
    if let Value::Object(map) = value {
        Some(map)
    } else {
        diagnostics.error("", "module must be a mapping");
        None
    }
}

struct Parser<'diagnostics> {
    diagnostics: &'diagnostics mut Diagnostics,
}

impl Parser<'_> {
    fn error(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.diagnostics.error(path, message);
    }

    fn warning(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.diagnostics.warning(path, message);
    }

    fn build(&mut self, root: &Map<String, Value>) -> ModuleDefinition {
        self.check_keys(root, &MODULE_KEYS, "");
        let id = self.required_string(root, "id", "").unwrap_or_default();
        if !id.is_empty() && !is_valid_module_id(&id) {
            self.error(
                "id",
                "must use letters, digits, underscores, hyphens and single dots",
            );
        }
        let name = self.required_string(root, "name", "").unwrap_or_default();
        let version = self
            .required_string(root, "version", "")
            .unwrap_or_default();
        let api_value = self.int_field(root, "api", "", true, None, None);
        let api = api_value.unwrap_or(PROTOCOL_API);
        if let Some(value) = api_value.filter(|value| *value != PROTOCOL_API) {
            self.error(
                "api",
                format!("unsupported api {value}; this host supports {PROTOCOL_API}"),
            );
        }
        let packages = self
            .string_list(root, "packages", "", true)
            .unwrap_or_default();
        let author = self.required_string(root, "author", "").unwrap_or_default();
        let license = self
            .required_string(root, "license", "")
            .unwrap_or_default();
        let description = self
            .required_string(root, "description", "")
            .unwrap_or_default();
        let screens = self.screens_field(root);

        let mut seen = HashSet::new();
        for (index, screen) in screens.iter().enumerate() {
            if !screen.id.is_empty() && !seen.insert(screen.id.clone()) {
                self.error(
                    format!("screens[{index}].id"),
                    format!("duplicate screen id `{}`", screen.id),
                );
            }
        }
        let mut state_keys = HashSet::new();
        for screen in &screens {
            if let Some(view) = &screen.view {
                for action in &view.actions {
                    state_keys.extend(action.state.keys().cloned());
                }
            }
        }
        for (index, screen) in screens.iter().enumerate() {
            for key in screen.when_state.keys() {
                if !state_keys.contains(key) {
                    self.warning(
                        format!("screens[{index}].whenState.{key}"),
                        format!("state key `{key}` is never set by an action"),
                    );
                }
            }
        }

        ModuleDefinition {
            id,
            name,
            version,
            api,
            packages,
            author,
            license,
            description,
            screens,
        }
    }

    fn screens_field(&mut self, root: &Map<String, Value>) -> Vec<ScreenDefinition> {
        let Some(raw) = root.get("screens") else {
            self.error("screens", "is required");
            return Vec::new();
        };
        if raw.is_null() {
            self.error("screens", "is required");
            return Vec::new();
        }
        let Some(list) = raw.as_array() else {
            self.error("screens", "must be a list");
            return Vec::new();
        };
        if list.is_empty() {
            self.error("screens", "must contain at least one screen");
            return Vec::new();
        }
        let mut screens = Vec::new();
        for (index, item) in list.iter().enumerate() {
            if let Some(screen) = self.screen(item, &format!("screens[{index}]")) {
                screens.push(screen);
            }
        }
        screens
    }

    fn screen(&mut self, value: &Value, path: &str) -> Option<ScreenDefinition> {
        let Some(map) = value.as_object() else {
            self.error(path, "screen must be a mapping");
            return None;
        };
        self.check_keys(map, &SCREEN_KEYS, path);
        let id = self.required_string(map, "id", path).unwrap_or_default();
        let match_path = join(path, "match");
        let matcher = match map.get("match") {
            Some(raw) if !raw.is_null() => self.screen_match(raw, &match_path),
            _ => {
                self.error(match_path, "is required");
                ScreenMatch::default()
            }
        };
        let when_state = self.state_map(map, "whenState", path);
        let view = match map.get("view") {
            Some(raw) if !raw.is_null() => self.view_definition(raw, &join(path, "view")),
            _ => None,
        };
        Some(ScreenDefinition {
            id,
            matcher,
            when_state,
            view,
        })
    }

    fn screen_match(&mut self, value: &Value, path: &str) -> ScreenMatch {
        let Some(map) = value.as_object() else {
            self.error(path, "match must be a mapping");
            return ScreenMatch::default();
        };
        if map.is_empty() {
            self.error(path, "match must contain at least one field");
        }
        self.check_keys(map, &MATCH_KEYS, path);
        let matcher = ScreenMatch {
            text: self.optional_string(map, "text", path),
            text_contains: self.optional_string(map, "textContains", path),
            desc: self.optional_string(map, "desc", path),
            desc_contains: self.optional_string(map, "descContains", path),
            view_id: self.optional_string(map, "viewId", path),
            class_name: self.optional_string(map, "cls", path),
            clickable: self.optional_boolean(map, "clickable", path),
            not_text_contains: self.optional_string(map, "notTextContains", path),
            all_text_contains: self.string_list(map, "allTextContains", path, false),
            any_text_contains: self.string_list(map, "anyTextContains", path, false),
        };
        let positive = matcher.text.is_some()
            || matcher.text_contains.is_some()
            || matcher.desc.is_some()
            || matcher.desc_contains.is_some()
            || matcher.view_id.is_some()
            || matcher.class_name.is_some()
            || matcher.clickable.is_some()
            || matcher.all_text_contains.is_some()
            || matcher.any_text_contains.is_some();
        if !positive && !map.is_empty() {
            self.warning(
                path,
                "has no positive field; it matches pages that merely lack the forbidden text",
            );
        }
        matcher
    }

    fn view_definition(&mut self, value: &Value, path: &str) -> Option<ViewDefinition> {
        let Some(map) = value.as_object() else {
            self.error(path, "view must be a mapping or null");
            return None;
        };
        self.check_keys(map, &VIEW_KEYS, path);
        let title = self.required_string(map, "title", path).unwrap_or_default();
        self.check_length(&title, MAX_TITLE_CHARS, &join(path, "title"), "title");
        let subtitle = self.subtitle_source(map, path);
        let layout = self.layout_field(map, path);
        let metrics = self.metrics_field(map, path);
        let actions = self.actions_field(map, path, layout);
        Some(ViewDefinition {
            title,
            subtitle,
            metrics,
            actions,
            layout,
        })
    }

    fn subtitle_source(&mut self, map: &Map<String, Value>, path: &str) -> Option<ValueSource> {
        let raw = map.get("subtitle")?;
        if raw.is_null() {
            return None;
        }
        let subtitle_path = join(path, "subtitle");
        match raw {
            Value::String(text) => {
                if text.trim().is_empty() {
                    self.error(subtitle_path, "must not be empty");
                    return None;
                }
                self.check_length(text, MAX_SUBTITLE_CHARS, &subtitle_path, "subtitle");
                Some(ValueSource::Literal(LiteralValue::Text(text.clone())))
            }
            Value::Object(_) => self.extract_source(raw, &subtitle_path),
            _ => {
                self.error(subtitle_path, "must be a string or an extract mapping");
                None
            }
        }
    }

    fn layout_field(&mut self, map: &Map<String, Value>, path: &str) -> Layout {
        match map.get("layout") {
            None | Some(Value::Null) => Layout::List,
            Some(Value::String(value)) if value == "list" => Layout::List,
            Some(Value::String(value)) if value == "grid" => Layout::Grid,
            Some(_) => {
                self.error(join(path, "layout"), "must be `list` or `grid`");
                Layout::List
            }
        }
    }

    fn metrics_field(&mut self, view: &Map<String, Value>, path: &str) -> Vec<MetricDefinition> {
        let Some(raw) = view.get("metrics") else {
            return Vec::new();
        };
        if raw.is_null() {
            return Vec::new();
        }
        let metrics_path = join(path, "metrics");
        let Some(list) = raw.as_array() else {
            self.error(metrics_path, "must be a list");
            return Vec::new();
        };
        if list.len() > MAX_METRICS {
            self.error(&metrics_path, format!("at most {MAX_METRICS} metrics"));
        }
        let mut metrics = Vec::new();
        let mut ids = HashSet::new();
        for (index, item) in list.iter().enumerate() {
            let metric_path = format!("{metrics_path}[{index}]");
            let Some(metric) = self.metric_definition(item, &metric_path) else {
                continue;
            };
            if !metric.id.is_empty() && !ids.insert(metric.id.clone()) {
                self.error(
                    format!("{metric_path}.id"),
                    format!("duplicate metric id `{}`", metric.id),
                );
            }
            metrics.push(metric);
        }
        metrics
    }

    fn metric_definition(&mut self, value: &Value, path: &str) -> Option<MetricDefinition> {
        let Some(map) = value.as_object() else {
            self.error(path, "metric must be a mapping");
            return None;
        };
        self.check_keys(map, &METRIC_KEYS, path);
        let id = self.required_string(map, "id", path).unwrap_or_default();
        let label = self.required_string(map, "label", path).unwrap_or_default();
        let source = self.required_value_source(map, "value", path);
        let unit = self.required_string(map, "unit", path).unwrap_or_default();
        let precision = self
            .int_field(map, "precision", path, true, Some(0), Some(2))
            .and_then(|value| u8::try_from(value).ok())
            .unwrap_or(0);
        let tone = self.tone_field(map, path);
        let progress = self.progress_field(map, path);
        Some(MetricDefinition {
            id,
            label,
            value: source,
            unit,
            precision,
            tone,
            progress,
        })
    }

    fn tone_field(&mut self, map: &Map<String, Value>, path: &str) -> Tone {
        match map.get("tone") {
            None | Some(Value::Null) => Tone::Normal,
            Some(Value::String(value)) if value == "normal" => Tone::Normal,
            Some(Value::String(value)) if value == "ok" => Tone::Ok,
            Some(Value::String(value)) if value == "warn" => Tone::Warn,
            Some(Value::String(value)) if value == "danger" => Tone::Danger,
            Some(_) => {
                self.error(join(path, "tone"), "must be normal, ok, warn or danger");
                Tone::Normal
            }
        }
    }

    fn progress_field(
        &mut self,
        metric: &Map<String, Value>,
        path: &str,
    ) -> Option<ProgressDefinition> {
        let raw = metric.get("progress")?;
        if raw.is_null() {
            return None;
        }
        let progress_path = join(path, "progress");
        let Some(progress) = raw.as_object() else {
            self.error(&progress_path, "must be a mapping");
            return None;
        };
        self.check_keys(progress, &PROGRESS_KEYS, &progress_path);
        let current = self.required_value_source(progress, "current", &progress_path);
        let total = self.required_value_source(progress, "total", &progress_path);
        if !is_numeric_source(&current) {
            self.error(
                join(&progress_path, "current"),
                "must be a number or a number extract",
            );
        }
        if !is_numeric_source(&total) {
            self.error(
                join(&progress_path, "total"),
                "must be a number or a number extract",
            );
        }
        Some(ProgressDefinition { current, total })
    }

    fn required_value_source(
        &mut self,
        map: &Map<String, Value>,
        key: &str,
        path: &str,
    ) -> ValueSource {
        let field_path = join(path, key);
        let missing = !map.contains_key(key) || map.get(key).is_some_and(Value::is_null);
        if missing {
            self.error(field_path, "is required");
        }
        self.value_source(map, key, path)
            .unwrap_or(ValueSource::Literal(LiteralValue::Text(String::new())))
    }

    fn value_source(
        &mut self,
        map: &Map<String, Value>,
        key: &str,
        path: &str,
    ) -> Option<ValueSource> {
        let raw = map.get(key)?;
        if raw.is_null() {
            return None;
        }
        let field_path = join(path, key);
        match raw {
            Value::String(text) => {
                if text.trim().is_empty() {
                    self.error(field_path, "must not be empty");
                    None
                } else {
                    Some(ValueSource::Literal(LiteralValue::Text(text.clone())))
                }
            }
            Value::Number(_) => self
                .number_literal(raw, &field_path)
                .map(|number| ValueSource::Literal(LiteralValue::Number(number))),
            Value::Object(_) => self.extract_source(raw, &field_path),
            _ => {
                self.error(
                    field_path,
                    "must be a string, a number or an extract mapping",
                );
                None
            }
        }
    }

    fn extract_source(&mut self, value: &Value, path: &str) -> Option<ValueSource> {
        let Some(map) = value.as_object() else {
            self.error(path, "must be an extract mapping");
            return None;
        };
        self.check_keys(map, &["extract"], path);
        let inner_path = join(path, "extract");
        let Some(inner) = map.get("extract") else {
            self.error(inner_path, "is required");
            return None;
        };
        if inner.is_null() {
            self.error(inner_path, "is required");
            return None;
        }
        let Some(inner_map) = inner.as_object() else {
            self.error(inner_path, "must be a mapping");
            return None;
        };
        self.check_keys(inner_map, &EXTRACT_KEYS, &inner_path);
        let selector_path = join(&inner_path, "select");
        let selector = match inner_map.get("select") {
            Some(raw) if !raw.is_null() => self.selector(raw, &selector_path, 0),
            _ => {
                self.error(selector_path, "is required");
                None
            }
        };
        let parse_path = join(&inner_path, "parse");
        let parse = match inner_map.get("parse") {
            Some(Value::String(value)) if value == "number" => Some(ParseMode::Number),
            Some(Value::String(value)) if value == "text" => Some(ParseMode::Text),
            Some(Value::String(_)) => {
                self.error(parse_path, "must be `number` or `text`");
                None
            }
            Some(value) if value.is_null() => {
                self.error(parse_path, "is required");
                None
            }
            Some(_) => {
                self.error(parse_path, "must be `number` or `text`");
                None
            }
            None => {
                self.error(parse_path, "is required");
                None
            }
        };
        Some(ValueSource::Extract {
            selector: selector?,
            parse: parse?,
        })
    }

    fn actions_field(
        &mut self,
        view: &Map<String, Value>,
        path: &str,
        layout: Layout,
    ) -> Vec<ActionDefinition> {
        let Some(raw) = view.get("actions") else {
            return Vec::new();
        };
        if raw.is_null() {
            return Vec::new();
        }
        let actions_path = join(path, "actions");
        let Some(list) = raw.as_array() else {
            self.error(actions_path, "must be a list");
            return Vec::new();
        };
        let (limit, layout_name) = if layout == Layout::Grid {
            (MAX_GRID_ACTIONS, "grid")
        } else {
            (MAX_LIST_ACTIONS, "list")
        };
        if list.len() > limit {
            self.error(
                &actions_path,
                format!("at most {limit} actions in {layout_name} layout"),
            );
        }
        let mut actions = Vec::new();
        let mut ids = HashSet::new();
        for (index, item) in list.iter().enumerate() {
            let action_path = format!("{actions_path}[{index}]");
            let Some(action) = self.action_definition(item, &action_path) else {
                continue;
            };
            if !action.id.is_empty() && !ids.insert(action.id.clone()) {
                self.error(
                    format!("{action_path}.id"),
                    format!("duplicate action id `{}`", action.id),
                );
            }
            actions.push(action);
        }
        actions
    }

    fn action_definition(&mut self, value: &Value, path: &str) -> Option<ActionDefinition> {
        let Some(map) = value.as_object() else {
            self.error(path, "action must be a mapping");
            return None;
        };
        self.check_keys(map, &ACTION_KEYS, path);
        let id = self.required_string(map, "id", path).unwrap_or_default();
        let label = self.required_string(map, "label", path).unwrap_or_default();
        self.check_length(
            &label,
            MAX_ACTION_LABEL_CHARS,
            &join(path, "label"),
            "label",
        );
        let icon = self.required_string(map, "icon", path).unwrap_or_default();
        if !icon.is_empty() && !SUPPORTED_ICONS.contains(&icon.as_str()) {
            self.error(join(path, "icon"), format!("unknown icon `{icon}`"));
        }
        let style = self.action_style(map, path);
        let confirm = self.confirm_field(map, path);
        let steps = self.steps_field(map, path);
        let state = self.state_map(map, "state", path);
        if !state.is_empty() && state_bytes(&state) > MAX_STATE_BYTES {
            self.error(
                join(path, "state"),
                format!("state is larger than {MAX_STATE_BYTES} bytes"),
            );
        }
        if style == ActionStyle::Danger && confirm.is_none() {
            self.error(
                join(path, "confirm"),
                "a danger action needs a confirm block",
            );
        }
        if confirm.is_none()
            && steps
                .iter()
                .any(|step| matches!(step, Step::OpenUri { .. }))
        {
            self.error(join(path, "steps"), "openUri needs a confirm block");
        }
        Some(ActionDefinition {
            id,
            label,
            icon,
            style,
            confirm,
            steps,
            state,
        })
    }

    fn action_style(&mut self, map: &Map<String, Value>, path: &str) -> ActionStyle {
        match map.get("style") {
            None | Some(Value::Null) => ActionStyle::Normal,
            Some(Value::String(value)) if value == "normal" => ActionStyle::Normal,
            Some(Value::String(value)) if value == "primary" => ActionStyle::Primary,
            Some(Value::String(value)) if value == "danger" => ActionStyle::Danger,
            Some(_) => {
                self.error(join(path, "style"), "must be normal, primary or danger");
                ActionStyle::Normal
            }
        }
    }

    fn confirm_field(&mut self, map: &Map<String, Value>, path: &str) -> Option<ConfirmDefinition> {
        let raw = map.get("confirm")?;
        if raw.is_null() {
            return None;
        }
        let confirm_path = join(path, "confirm");
        let Some(confirm) = raw.as_object() else {
            self.error(&confirm_path, "must be a mapping");
            return None;
        };
        self.check_keys(confirm, &CONFIRM_KEYS, &confirm_path);
        let title = self
            .required_string(confirm, "title", &confirm_path)
            .unwrap_or_default();
        let body = self
            .required_string(confirm, "body", &confirm_path)
            .unwrap_or_default();
        let ok = self
            .required_string(confirm, "ok", &confirm_path)
            .unwrap_or_default();
        let cancel = self
            .required_string(confirm, "cancel", &confirm_path)
            .unwrap_or_default();
        Some(ConfirmDefinition {
            title,
            body,
            ok,
            cancel,
        })
    }

    fn steps_field(&mut self, map: &Map<String, Value>, path: &str) -> Vec<Step> {
        let Some(raw) = map.get("steps") else {
            return Vec::new();
        };
        if raw.is_null() {
            return Vec::new();
        }
        let steps_path = join(path, "steps");
        let Some(list) = raw.as_array() else {
            self.error(&steps_path, "must be a list");
            return Vec::new();
        };
        if list.len() > MAX_STEPS {
            self.error(&steps_path, format!("at most {MAX_STEPS} steps"));
        }
        let mut steps = Vec::new();
        for (index, item) in list.iter().enumerate() {
            let step_path = format!("{steps_path}[{index}]");
            let Some(step) = self.step(item, &step_path) else {
                continue;
            };
            if (matches!(step, Step::Call { .. } | Step::OpenUri { .. })) && index != list.len() - 1
            {
                self.error(
                    &step_path,
                    "call and openUri are terminal and must be the last step",
                );
            }
            steps.push(step);
        }
        steps
    }

    fn step(&mut self, value: &Value, path: &str) -> Option<Step> {
        if let Value::String(operation) = value {
            if operation == "back" {
                return Some(Step::Back);
            }
            self.error(
                path,
                format!("unknown step `{operation}`; write operations as mappings except `back`"),
            );
            return None;
        }
        let Some(map) = value.as_object() else {
            self.error(path, "step must be a mapping with one operation");
            return None;
        };
        if map.len() != 1 {
            self.error(path, "step must contain exactly one operation");
            return None;
        }
        let (operation, argument) = map.iter().next()?;
        match operation.as_str() {
            "click" => {
                let selector = self.selector(argument, &join(path, "click"), 0)?;
                Some(Step::Click { select: selector })
            }
            "tap" => self.tap_step(argument, path),
            "back" => {
                if argument.is_null() {
                    Some(Step::Back)
                } else {
                    self.error(join(path, "back"), "back takes no value");
                    None
                }
            }
            "wait" => {
                let wait_path = join(path, "wait");
                let ms = self.int_literal(argument, &wait_path)?;
                if !(0..=MAX_WAIT_MS).contains(&ms) {
                    self.error(wait_path, format!("must be between 0 and {MAX_WAIT_MS} ms"));
                    return None;
                }
                Some(Step::Wait { ms })
            }
            "waitFor" => self.wait_for_step(argument, path),
            "scroll" => self.scroll_step(argument, path),
            "call" => self.call_step(argument, path),
            "openUri" => self.open_uri_step(argument, path),
            _ => {
                self.error(path, format!("unknown step operation `{operation}`"));
                None
            }
        }
    }

    fn tap_step(&mut self, argument: &Value, path: &str) -> Option<Step> {
        let Some(map) = argument.as_object() else {
            self.error(join(path, "tap"), "tap needs a selector mapping or a point");
            return None;
        };
        if map.contains_key("point") {
            if map.len() != 1 {
                self.error(
                    join(path, "tap"),
                    "point cannot be combined with selector fields",
                );
                return None;
            }
            let point_path = join(path, "tap.point");
            let Some(point) = map.get("point").and_then(Value::as_array) else {
                self.error(&point_path, "must be [x, y]");
                return None;
            };
            if point.len() != 2 {
                self.error(&point_path, "must be [x, y]");
                return None;
            }
            let x = self.coordinate(&point[0], &format!("{point_path}[0]"))?;
            let y = self.coordinate(&point[1], &format!("{point_path}[1]"))?;
            self.warning(
                point_path,
                "point taps depend on screen size; prefer a selector",
            );
            return Some(Step::Tap {
                select: None,
                point: Some(TapPoint { x, y }),
            });
        }
        let selector = self.selector(argument, &join(path, "tap"), 0)?;
        Some(Step::Tap {
            select: Some(selector),
            point: None,
        })
    }

    fn wait_for_step(&mut self, argument: &Value, path: &str) -> Option<Step> {
        let Some(map) = argument.as_object() else {
            self.error(join(path, "waitFor"), "waitFor needs a selector mapping");
            return None;
        };
        let wait_path = join(path, "waitFor");
        let timeout = self.timeout_field(map, &wait_path);
        let mut selector_map = map.clone();
        selector_map.remove("timeout");
        let selector = self.selector(&Value::Object(selector_map), &wait_path, 0)?;
        Some(Step::WaitFor {
            select: selector,
            timeout,
        })
    }

    fn scroll_step(&mut self, argument: &Value, path: &str) -> Option<Step> {
        let Some(map) = argument.as_object() else {
            self.error(
                join(path, "scroll"),
                "scroll needs a selector mapping and a direction",
            );
            return None;
        };
        let direction_path = join(path, "scroll.direction");
        let direction = match map.get("direction") {
            Some(Value::String(value)) if value == "up" => Some(ScrollDirection::Up),
            Some(Value::String(value)) if value == "down" => Some(ScrollDirection::Down),
            Some(Value::String(_)) => {
                self.error(&direction_path, "must be `up` or `down`");
                None
            }
            Some(value) if value.is_null() => {
                self.error(&direction_path, "is required");
                None
            }
            Some(_) => {
                self.error(&direction_path, "must be `up` or `down`");
                None
            }
            None => {
                self.error(&direction_path, "is required");
                None
            }
        };
        let mut selector_map = map.clone();
        selector_map.remove("direction");
        let selector = self.selector(&Value::Object(selector_map), &join(path, "scroll"), 0);
        Some(Step::Scroll {
            select: selector?,
            direction: direction?,
        })
    }

    fn call_step(&mut self, argument: &Value, path: &str) -> Option<Step> {
        let Value::String(number) = argument else {
            self.error(join(path, "call"), "call needs a string number");
            return None;
        };
        let length = number.chars().count();
        if !(3..=32).contains(&length) || !number.chars().all(is_call_char) {
            self.error(
                join(path, "call"),
                "number must contain 3 to 32 digits, spaces or + * # -",
            );
            return None;
        }
        Some(Step::Call {
            number: number.clone(),
        })
    }

    fn open_uri_step(&mut self, argument: &Value, path: &str) -> Option<Step> {
        let Value::String(uri) = argument else {
            self.error(join(path, "openUri"), "openUri needs a string URI");
            return None;
        };
        let uri_path = join(path, "openUri");
        let Some((scheme, rest)) = uri.split_once(':') else {
            self.error(&uri_path, "only https, tel and sms URIs are allowed");
            return None;
        };
        let scheme = scheme.to_ascii_lowercase();
        if !matches!(scheme.as_str(), "https" | "tel" | "sms") {
            self.error(&uri_path, "only https, tel and sms URIs are allowed");
            return None;
        }
        if rest.is_empty() {
            self.error(&uri_path, "URI is empty after its scheme");
            return None;
        }
        if uri
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
        {
            self.error(
                &uri_path,
                "URI must not contain whitespace or control characters",
            );
            return None;
        }
        Some(Step::OpenUri { uri: uri.clone() })
    }

    fn timeout_field(&mut self, map: &Map<String, Value>, path: &str) -> i32 {
        let Some(raw) = map.get("timeout") else {
            return DEFAULT_WAIT_FOR_MS;
        };
        let timeout_path = join(path, "timeout");
        let Some(value) = self.int_literal(raw, &timeout_path) else {
            return DEFAULT_WAIT_FOR_MS;
        };
        if !(1..=MAX_WAIT_FOR_MS).contains(&value) {
            self.error(
                timeout_path,
                format!("must be between 1 and {MAX_WAIT_FOR_MS} ms"),
            );
            return DEFAULT_WAIT_FOR_MS;
        }
        value
    }

    fn selector(&mut self, value: &Value, path: &str, depth: usize) -> Option<Selector> {
        if depth > MAX_SELECTOR_DEPTH {
            self.error(
                path,
                format!("selector nesting is deeper than {MAX_SELECTOR_DEPTH}"),
            );
            return None;
        }
        let Some(map) = value.as_object() else {
            self.error(path, "selector must be a mapping");
            return None;
        };
        if map.is_empty() {
            self.error(path, "selector must not be empty");
            return None;
        }
        self.check_keys(map, &SELECTOR_KEYS, path);
        let text = self.optional_string(map, "text", path);
        let text_contains = self.optional_string(map, "textContains", path);
        let not_text_contains = self.optional_string(map, "notTextContains", path);
        let desc = self.optional_string(map, "desc", path);
        let desc_contains = self.optional_string(map, "descContains", path);
        let view_id = self.optional_string(map, "viewId", path);
        let class_name = self.optional_string(map, "cls", path);
        let clickable = self.optional_boolean(map, "clickable", path);
        let enabled = self.optional_boolean(map, "enabled", path);
        if enabled == Some(false) {
            self.warning(
                join(path, "enabled"),
                "selectors only match enabled nodes; enabled: false never matches",
            );
        }
        let parent = self
            .nested_selector(map, "parent", path, depth)
            .map(Box::new);
        let within = self
            .nested_selector(map, "within", path, depth)
            .map(Box::new);
        let card_with = self
            .nested_selector(map, "cardWith", path, depth)
            .map(Box::new);
        let index_value = self.int_field(map, "index", path, false, Some(0), None);
        if depth > 0 && index_value.is_some() {
            self.warning(join(path, "index"), "index is ignored in nested selectors");
        }
        let positive = map.keys().any(|key| {
            key.as_str() != "index"
                && key.as_str() != "notTextContains"
                && SELECTOR_KEYS.contains(&key.as_str())
        });
        if !positive {
            self.error(path, "selector needs at least one matching field");
        }
        let index = index_value
            .and_then(|value| u32::try_from(value).ok())
            .filter(|value| *value != 0);
        Some(Selector {
            text,
            text_contains,
            not_text_contains,
            desc,
            desc_contains,
            view_id,
            class_name,
            clickable,
            enabled,
            parent,
            within,
            card_with,
            index,
        })
    }

    fn nested_selector(
        &mut self,
        map: &Map<String, Value>,
        key: &str,
        path: &str,
        depth: usize,
    ) -> Option<Selector> {
        let raw = map.get(key)?;
        let child_path = join(path, key);
        if raw.is_null() {
            self.error(child_path, "must be a selector mapping");
            return None;
        }
        self.selector(raw, &child_path, depth + 1)
    }

    fn state_map(&mut self, map: &Map<String, Value>, key: &str, path: &str) -> State {
        let Some(raw) = map.get(key) else {
            return State::new();
        };
        if raw.is_null() {
            return State::new();
        }
        let field_path = join(path, key);
        let Some(state) = raw.as_object() else {
            self.error(field_path, "must be a mapping");
            return State::new();
        };
        let mut result = State::new();
        for (state_key, state_value) in state {
            if state_key.trim().is_empty() {
                self.error(&field_path, "state keys must be non-empty strings");
                continue;
            }
            match state_value {
                Value::String(_) | Value::Bool(_) | Value::Number(_) => {
                    result.insert(state_key.clone(), state_value.clone());
                }
                Value::Null | Value::Array(_) | Value::Object(_) => {
                    self.error(
                        format!("{field_path}.{state_key}"),
                        "state values must be strings, numbers or booleans",
                    );
                }
            }
        }
        result
    }

    fn check_keys(&mut self, map: &Map<String, Value>, allowed: &[&str], path: &str) {
        for key in map.keys() {
            if !allowed.contains(&key.as_str()) {
                self.error(join(path, key), "unknown field");
            }
        }
    }

    fn required_string(
        &mut self,
        map: &Map<String, Value>,
        key: &str,
        path: &str,
    ) -> Option<String> {
        let field_path = join(path, key);
        let Some(raw) = map.get(key) else {
            self.error(&field_path, "is required");
            return None;
        };
        if raw.is_null() {
            self.error(&field_path, "is required");
            return None;
        }
        self.optional_string(map, key, path)
    }

    fn optional_string(
        &mut self,
        map: &Map<String, Value>,
        key: &str,
        path: &str,
    ) -> Option<String> {
        let raw = map.get(key)?;
        let field_path = join(path, key);
        let Some(text) = raw.as_str() else {
            self.error(&field_path, "must be a string");
            return None;
        };
        if text.trim().is_empty() {
            self.error(&field_path, "must not be empty");
            return None;
        }
        Some(text.to_owned())
    }

    fn optional_boolean(
        &mut self,
        map: &Map<String, Value>,
        key: &str,
        path: &str,
    ) -> Option<bool> {
        let raw = map.get(key)?;
        let Some(value) = raw.as_bool() else {
            self.error(join(path, key), "must be a boolean");
            return None;
        };
        Some(value)
    }

    fn string_list(
        &mut self,
        map: &Map<String, Value>,
        key: &str,
        path: &str,
        required: bool,
    ) -> Option<Vec<String>> {
        let field_path = join(path, key);
        let Some(raw) = map.get(key) else {
            if required {
                self.error(&field_path, "is required");
            }
            return None;
        };
        if raw.is_null() {
            if required {
                self.error(&field_path, "is required");
            }
            return None;
        }
        let Some(list) = raw.as_array() else {
            self.error(&field_path, "must be a list of strings");
            return None;
        };
        if list.is_empty() {
            self.error(&field_path, "must not be empty");
            return None;
        }
        let mut result = Vec::new();
        for (index, item) in list.iter().enumerate() {
            let Some(text) = item.as_str() else {
                self.error(
                    format!("{field_path}[{index}]"),
                    "must be a non-empty string",
                );
                continue;
            };
            if text.trim().is_empty() {
                self.error(
                    format!("{field_path}[{index}]"),
                    "must be a non-empty string",
                );
                continue;
            }
            result.push(text.to_owned());
        }
        Some(result)
    }

    fn int_field(
        &mut self,
        map: &Map<String, Value>,
        key: &str,
        path: &str,
        required: bool,
        min: Option<i32>,
        max: Option<i32>,
    ) -> Option<i32> {
        let field_path = join(path, key);
        let Some(raw) = map.get(key) else {
            if required {
                self.error(&field_path, "is required");
            }
            return None;
        };
        if raw.is_null() {
            if required {
                self.error(&field_path, "is required");
            }
            return None;
        }
        let value = self.int_literal(raw, &field_path)?;
        if let Some(minimum) = min
            && value < minimum
        {
            self.error(&field_path, format!("must be at least {minimum}"));
            return None;
        }
        if let Some(maximum) = max
            && value > maximum
        {
            self.error(&field_path, format!("must be at most {maximum}"));
            return None;
        }
        Some(value)
    }

    fn int_literal(&mut self, raw: &Value, path: &str) -> Option<i32> {
        let value = raw.as_i64().and_then(|value| i32::try_from(value).ok());
        if value.is_none() {
            self.error(path, "must be an integer");
        }
        value
    }

    fn coordinate(&mut self, raw: &Value, path: &str) -> Option<i32> {
        let value = self.int_literal(raw, path)?;
        if value < 0 {
            self.error(path, "must not be negative");
            return None;
        }
        Some(value)
    }

    fn number_literal(&mut self, raw: &Value, path: &str) -> Option<f64> {
        let value = raw.as_f64();
        if value.is_none_or(|number| !number.is_finite()) {
            self.error(path, "must be a finite number");
            return None;
        }
        value
    }

    fn check_length(&mut self, text: &str, max: usize, path: &str, label: &str) {
        if text.chars().count() > max {
            self.error(path, format!("{label} must be at most {max} characters"));
        }
    }
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}

fn is_valid_module_id(id: &str) -> bool {
    let mut characters = id.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    let mut previous_dot = false;
    for character in characters {
        if character == '.' {
            if previous_dot {
                return false;
            }
            previous_dot = true;
        } else if character.is_ascii_alphanumeric() || character == '_' || character == '-' {
            previous_dot = false;
        } else {
            return false;
        }
    }
    !previous_dot
}

const fn is_call_char(character: char) -> bool {
    character.is_ascii_digit() || matches!(character, '+' | '*' | '#' | '-' | ' ')
}

fn is_numeric_source(source: &ValueSource) -> bool {
    match source {
        ValueSource::Literal(LiteralValue::Number(_)) => true,
        ValueSource::Literal(LiteralValue::Text(_)) => false,
        ValueSource::Extract { parse, .. } => *parse == ParseMode::Number,
    }
}
