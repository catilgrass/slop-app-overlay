//! XML parsing and validation for module interface descriptions.

use std::collections::HashSet;
use std::fmt::Write as _;

use roxmltree::{Document, Node};

use crate::diagnostic::Diagnostics;
use crate::protocol::{
    ActionStyle, ConfirmDefinition, Layout, MAX_ACTION_LABEL_CHARS, MAX_GRID_ACTIONS,
    MAX_LIST_ACTIONS, MAX_METRICS, MAX_MODULE_CODE_POINTS, MAX_PAGER_ACTIONS, MAX_SUBTITLE_CHARS,
    MAX_TITLE_CHARS, SUPPORTED_ICONS, Tone,
};

/// Parsed interface screens for one module.
#[derive(Debug, Clone)]
pub struct UiDocument {
    /// Screens in declaration order.
    pub screens: Vec<UiScreen>,
}

impl UiDocument {
    /// Returns the screen with the given identifier.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<&UiScreen> {
        self.screens.iter().find(|screen| screen.id == id)
    }
}

/// One interface screen and its header, metrics and actions.
#[derive(Debug, Clone)]
pub struct UiScreen {
    /// Screen identifier.
    pub id: String,
    /// Header title.
    pub title: String,
    /// Optional header subtitle.
    pub subtitle: Option<UiSubtitle>,
    /// Metric cards in display order.
    pub metrics: Vec<UiMetric>,
    /// Action buttons in display order.
    pub actions: Vec<UiAction>,
    /// Action list layout.
    pub layout: Layout,
}

/// How a screen supplies its header subtitle.
#[derive(Debug, Clone)]
pub enum UiSubtitle {
    /// Text written into the interface file.
    Literal(String),
    /// Identifier of a data value resolved at run time.
    Reference(String),
}

/// One editable metric card.
#[derive(Debug, Clone)]
pub struct UiMetric {
    /// Metric identifier.
    pub id: String,
    /// Short label.
    pub label: String,
    /// Data identifier supplying the value.
    pub value_ref: String,
    /// Unit shown after the value.
    pub unit: String,
    /// Number of decimal places.
    pub precision: u8,
    /// Visual tone.
    pub tone: Tone,
    /// Optional progress pair.
    pub progress: Option<UiProgress>,
}

/// The two data references of a metric progress bar.
#[derive(Debug, Clone)]
pub struct UiProgress {
    /// Data identifier for the current amount.
    pub current_ref: String,
    /// Data identifier for the total amount.
    pub total_ref: String,
}

/// One editable action button.
#[derive(Debug, Clone)]
pub struct UiAction {
    /// Action identifier shared with the behavior file.
    pub id: String,
    /// Text shown on the button.
    pub label: String,
    /// Host icon name.
    pub icon: String,
    /// Visual weight.
    pub style: ActionStyle,
    /// Optional hue override for the button color.
    pub hue: Option<u16>,
    pub(crate) confirm: Option<ConfirmDefinition>,
}

impl UiAction {
    /// Whether this action shows a confirmation dialog before it runs.
    #[must_use]
    pub const fn has_confirm(&self) -> bool {
        self.confirm.is_some()
    }
}

pub fn ui_screen_path(id: &str) -> String {
    format!("ui.xml screen[{id}]")
}

pub fn parse_ui(source: &str, diagnostics: &mut Diagnostics) -> Option<UiDocument> {
    Parser { diagnostics }.parse(source)
}

/// Parses a complete UI document, returning its errors as one message.
///
/// # Errors
///
/// Returns when the source is not valid XML, fails the UI schema rules or has
/// no interface document.
pub fn parse_ui_document(source: &str) -> Result<UiDocument, String> {
    let mut diagnostics = Diagnostics::default();
    let document = parse_ui(source, &mut diagnostics);
    if diagnostics.errors.is_empty()
        && let Some(document) = document
    {
        return Ok(document);
    }
    if diagnostics.errors.is_empty() {
        return Err("ui document could not be parsed".to_string());
    }
    Err(diagnostics
        .errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; "))
}

/// Writes an interface document in canonical XML order.
///
/// The writer keeps every field the parser models. It emits a fixed
/// indentation and drops comments and formatting from the previous source.
#[must_use]
pub fn write_ui_document(document: &UiDocument) -> String {
    let mut output = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ui>\n");
    for screen in &document.screens {
        write!(output, "  <screen").ok();
        attribute(&mut output, "id", &screen.id);
        output.push_str(">\n");

        output.push_str("    <header");
        attribute(&mut output, "title", &screen.title);
        match &screen.subtitle {
            Some(UiSubtitle::Literal(text)) => attribute(&mut output, "subtitle", text),
            Some(UiSubtitle::Reference(reference)) => {
                attribute(&mut output, "subtitleRef", reference);
            }
            None => {}
        }
        output.push_str("/>\n");

        if !screen.metrics.is_empty() {
            output.push_str("    <metrics>\n");
            for metric in &screen.metrics {
                write!(output, "      <metric").ok();
                attribute(&mut output, "id", &metric.id);
                attribute(&mut output, "label", &metric.label);
                attribute(&mut output, "valueRef", &metric.value_ref);
                attribute(&mut output, "unit", &metric.unit);
                attribute(&mut output, "precision", &metric.precision.to_string());
                if metric.tone != Tone::Normal {
                    attribute(&mut output, "tone", tone_name(metric.tone));
                }
                if let Some(progress) = &metric.progress {
                    output.push_str(">\n        <progress");
                    attribute(&mut output, "currentRef", &progress.current_ref);
                    attribute(&mut output, "totalRef", &progress.total_ref);
                    output.push_str("/>\n      </metric>\n");
                } else {
                    output.push_str("/>\n");
                }
            }
            output.push_str("    </metrics>\n");
        }

        if !screen.actions.is_empty() {
            output.push_str("    <actions");
            attribute(&mut output, "layout", layout_name(screen.layout));
            output.push_str(">\n");
            for action in &screen.actions {
                write!(output, "      <action").ok();
                attribute(&mut output, "id", &action.id);
                attribute(&mut output, "label", &action.label);
                attribute(&mut output, "icon", &action.icon);
                if action.style != ActionStyle::Normal {
                    attribute(&mut output, "style", style_name(action.style));
                }
                if let Some(hue) = action.hue {
                    attribute(&mut output, "hue", &hue.to_string());
                }
                if let Some(confirm) = &action.confirm {
                    output.push_str(">\n        <confirm");
                    attribute(&mut output, "title", &confirm.title);
                    attribute(&mut output, "body", &confirm.body);
                    attribute(&mut output, "ok", &confirm.ok);
                    attribute(&mut output, "cancel", &confirm.cancel);
                    output.push_str("/>\n      </action>\n");
                } else {
                    output.push_str("/>\n");
                }
            }
            output.push_str("    </actions>\n");
        }
        output.push_str("  </screen>\n");
    }
    output.push_str("</ui>\n");
    output
}

fn attribute(output: &mut String, name: &str, value: &str) {
    write!(output, " {name}=\"").ok();
    for character in value.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&apos;"),
            character => output.push(character),
        }
    }
    output.push('"');
}

const fn style_name(style: ActionStyle) -> &'static str {
    match style {
        ActionStyle::Normal => "normal",
        ActionStyle::Primary => "primary",
        ActionStyle::Danger => "danger",
    }
}

const fn tone_name(tone: Tone) -> &'static str {
    match tone {
        Tone::Normal => "normal",
        Tone::Ok => "ok",
        Tone::Warn => "warn",
        Tone::Danger => "danger",
    }
}

const fn layout_name(layout: Layout) -> &'static str {
    match layout {
        Layout::List => "list",
        Layout::Grid => "grid",
        Layout::Pager => "pager",
    }
}

struct Parser<'diagnostics> {
    diagnostics: &'diagnostics mut Diagnostics,
}

impl Parser<'_> {
    fn parse(&mut self, source: &str) -> Option<UiDocument> {
        if source.trim().is_empty() {
            self.error("ui.xml", "ui file is empty");
            return None;
        }
        if source.chars().count() > MAX_MODULE_CODE_POINTS {
            self.error(
                "ui.xml",
                format!("ui file is larger than {MAX_MODULE_CODE_POINTS} characters"),
            );
            return None;
        }
        if source.contains("<!DOCTYPE") || source.contains("<!ENTITY") {
            self.error("ui.xml", "DOCTYPE and entity declarations are not allowed");
            return None;
        }
        let document = match Document::parse(source) {
            Ok(document) => document,
            Err(error) => {
                self.error("ui.xml", format!("invalid XML: {error}"));
                return None;
            }
        };
        let root = document.root_element();
        if root.tag_name().name() != "ui" {
            self.error("ui.xml", "root element must be <ui>");
            return None;
        }
        if root
            .descendants()
            .any(|node| node.is_element() && node.tag_name().namespace().is_some())
        {
            self.error("ui.xml", "XML namespaces are not allowed");
        }
        self.check_attributes(root, &[], "ui.xml");
        let mut screens = Vec::new();
        let mut ids = HashSet::new();
        for (index, element) in self.children(root, "ui.xml").into_iter().enumerate() {
            if element.tag_name().name() != "screen" {
                self.error(
                    format!("ui.xml.{}", element.tag_name().name()),
                    "unknown element; expected <screen>",
                );
                continue;
            }
            if let Some(screen) = self.parse_screen(element, index) {
                if screen.id.is_empty() {
                    continue;
                }
                if ids.insert(screen.id.clone()) {
                    screens.push(screen);
                } else {
                    self.error(ui_screen_path(&screen.id), "duplicate screen id");
                }
            }
        }
        Some(UiDocument { screens })
    }

    fn parse_screen(&mut self, element: Node<'_, '_>, index: usize) -> Option<UiScreen> {
        let preliminary_path = format!("ui.xml screen[{index}]");
        let id = self.required_attribute(element, "id", &preliminary_path);
        let path = id
            .as_ref()
            .map_or(preliminary_path, |id| ui_screen_path(id));
        self.check_attributes(element, &["id"], &path);
        let mut header: Option<(String, Option<UiSubtitle>)> = None;
        let mut metrics: Option<Vec<UiMetric>> = None;
        let mut actions: Option<Vec<UiAction>> = None;
        let mut layout = Layout::List;
        for child in self.children(element, &path) {
            match child.tag_name().name() {
                "header" => {
                    if header.is_some() || metrics.is_some() || actions.is_some() {
                        self.error(
                            format!("{path}.header"),
                            "header must be the first and only header",
                        );
                    } else {
                        header = Some(self.parse_header(child, &format!("{path}.header")));
                    }
                }
                "metrics" => {
                    if header.is_none() {
                        self.error(
                            format!("{path}.metrics"),
                            "metrics must appear after the header",
                        );
                    }
                    if metrics.is_some() || actions.is_some() {
                        self.error(
                            format!("{path}.metrics"),
                            "metrics must appear before actions and only once",
                        );
                    } else {
                        metrics = Some(self.parse_metrics(child, &format!("{path}.metrics")));
                    }
                }
                "actions" => {
                    if header.is_none() {
                        self.error(
                            format!("{path}.actions"),
                            "actions must appear after the header",
                        );
                    }
                    if actions.is_some() {
                        self.error(format!("{path}.actions"), "actions must appear only once");
                    } else {
                        let parsed = self.parse_actions(child, &format!("{path}.actions"));
                        actions = Some(parsed.0);
                        layout = parsed.1;
                    }
                }
                name => self.error(format!("{path}.{name}"), "unknown element"),
            }
        }
        let id = id?;
        let Some(header) = header else {
            self.error(format!("{path}.header"), "is required");
            return Some(UiScreen {
                title: String::new(),
                id,
                subtitle: None,
                metrics: Vec::new(),
                actions: Vec::new(),
                layout: Layout::List,
            });
        };
        Some(UiScreen {
            id,
            title: header.0,
            subtitle: header.1,
            metrics: metrics.unwrap_or_default(),
            actions: actions.unwrap_or_default(),
            layout,
        })
    }

    fn parse_header(&mut self, element: Node<'_, '_>, path: &str) -> (String, Option<UiSubtitle>) {
        self.check_attributes(element, &["title", "subtitle", "subtitleRef"], path);
        for child in self.children(element, path) {
            self.error(
                format!("{path}.{}", child.tag_name().name()),
                "header must not contain elements",
            );
        }
        let title = self
            .required_attribute(element, "title", path)
            .unwrap_or_default();
        self.check_length(&title, MAX_TITLE_CHARS, &format!("{path}.title"), "title");
        let subtitle = self.optional_attribute(element, "subtitle", path);
        let subtitle_ref = self.optional_attribute(element, "subtitleRef", path);
        if subtitle.is_some() && subtitle_ref.is_some() {
            self.error(
                format!("{path}.subtitle"),
                "subtitle and subtitleRef cannot be combined",
            );
        }
        if let Some(subtitle) = &subtitle {
            self.check_length(
                subtitle,
                MAX_SUBTITLE_CHARS,
                &format!("{path}.subtitle"),
                "subtitle",
            );
        }
        let source = match (subtitle, subtitle_ref) {
            (_, Some(data_id)) => Some(UiSubtitle::Reference(data_id)),
            (Some(text), None) => Some(UiSubtitle::Literal(text)),
            (None, None) => None,
        };
        (title, source)
    }

    fn parse_metrics(&mut self, element: Node<'_, '_>, path: &str) -> Vec<UiMetric> {
        self.check_attributes(element, &[], path);
        let children = self.children(element, path);
        if children.is_empty() {
            self.error(path, "metrics must contain at least one metric");
        }
        if children.len() > MAX_METRICS {
            self.error(path, format!("at most {MAX_METRICS} metrics"));
        }
        let mut metrics = Vec::new();
        let mut ids = HashSet::new();
        for (index, child) in children.into_iter().enumerate() {
            let metric_path = format!("{path}[{index}]");
            if child.tag_name().name() != "metric" {
                self.error(&metric_path, "unknown element; expected <metric>");
                continue;
            }
            let metric = self.parse_metric(child, &metric_path);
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

    fn parse_metric(&mut self, element: Node<'_, '_>, path: &str) -> UiMetric {
        self.check_attributes(
            element,
            &["id", "label", "valueRef", "unit", "precision", "tone"],
            path,
        );
        let mut progress = None;
        for child in self.children(element, path) {
            if child.tag_name().name() != "progress" {
                self.error(
                    format!("{path}.{}", child.tag_name().name()),
                    "unknown element; expected <progress>",
                );
            } else if progress.is_some() {
                self.error(format!("{path}.progress"), "at most one progress element");
            } else {
                progress = Some(self.parse_progress(child, &format!("{path}.progress")));
            }
        }
        let id = self
            .required_attribute(element, "id", path)
            .unwrap_or_default();
        let label = self
            .required_attribute(element, "label", path)
            .unwrap_or_default();
        let value_ref = self
            .required_attribute(element, "valueRef", path)
            .unwrap_or_default();
        let unit = self
            .required_attribute(element, "unit", path)
            .unwrap_or_default();
        let precision = self
            .int_attribute(element, "precision", path, true, 0, 2)
            .and_then(|value| u8::try_from(value).ok())
            .unwrap_or_default();
        let tone = self.parse_tone(element, path);
        UiMetric {
            id,
            label,
            value_ref,
            unit,
            precision,
            tone,
            progress,
        }
    }

    fn parse_progress(&mut self, element: Node<'_, '_>, path: &str) -> UiProgress {
        self.check_attributes(element, &["currentRef", "totalRef"], path);
        for child in self.children(element, path) {
            self.error(
                format!("{path}.{}", child.tag_name().name()),
                "progress must not contain elements",
            );
        }
        let current_ref = self
            .required_attribute(element, "currentRef", path)
            .unwrap_or_default();
        let total_ref = self
            .required_attribute(element, "totalRef", path)
            .unwrap_or_default();
        UiProgress {
            current_ref,
            total_ref,
        }
    }

    fn parse_actions(&mut self, element: Node<'_, '_>, path: &str) -> (Vec<UiAction>, Layout) {
        self.check_attributes(element, &["layout"], path);
        let layout = self.parse_layout(element, path);
        let children = self.children(element, path);
        if children.is_empty() {
            self.error(path, "actions must contain at least one action");
        }
        let (limit, layout_name) = match layout {
            Layout::List => (MAX_LIST_ACTIONS, "list"),
            Layout::Grid => (MAX_GRID_ACTIONS, "grid"),
            Layout::Pager => (MAX_PAGER_ACTIONS, "pager"),
        };
        if children.len() > limit {
            self.error(
                path,
                format!("at most {limit} actions in {layout_name} layout"),
            );
        }
        let mut actions = Vec::new();
        let mut ids = HashSet::new();
        for (index, child) in children.into_iter().enumerate() {
            let action_path = format!("{path}[{index}]");
            if child.tag_name().name() != "action" {
                self.error(&action_path, "unknown element; expected <action>");
                continue;
            }
            let action = self.parse_action(child, &action_path);
            if !action.id.is_empty() && !ids.insert(action.id.clone()) {
                self.error(
                    format!("{action_path}.id"),
                    format!("duplicate action id `{}`", action.id),
                );
            }
            actions.push(action);
        }
        (actions, layout)
    }

    fn parse_action(&mut self, element: Node<'_, '_>, path: &str) -> UiAction {
        self.check_attributes(element, &["id", "label", "icon", "style", "hue"], path);
        let mut confirm = None;
        for child in self.children(element, path) {
            if child.tag_name().name() != "confirm" {
                self.error(
                    format!("{path}.{}", child.tag_name().name()),
                    "unknown element; expected <confirm>",
                );
            } else if confirm.is_some() {
                self.error(format!("{path}.confirm"), "at most one confirm block");
            } else {
                confirm = Some(self.parse_confirm(child, &format!("{path}.confirm")));
            }
        }
        let id = self
            .required_attribute(element, "id", path)
            .unwrap_or_default();
        let label = self
            .required_attribute(element, "label", path)
            .unwrap_or_default();
        self.check_length(
            &label,
            MAX_ACTION_LABEL_CHARS,
            &format!("{path}.label"),
            "label",
        );
        let icon = self
            .required_attribute(element, "icon", path)
            .unwrap_or_default();
        if !icon.is_empty() && !SUPPORTED_ICONS.contains(&icon.as_str()) {
            self.error(format!("{path}.icon"), format!("unknown icon `{icon}`"));
        }
        let style = self.parse_style(element, path);
        let hue = self
            .int_attribute(element, "hue", path, false, 0, 359)
            .and_then(|value| u16::try_from(value).ok());
        if style == ActionStyle::Danger && confirm.is_none() {
            self.error(
                format!("{path}.confirm"),
                "a danger action needs a confirm block",
            );
        }
        UiAction {
            id,
            label,
            icon,
            style,
            hue,
            confirm,
        }
    }

    fn parse_confirm(&mut self, element: Node<'_, '_>, path: &str) -> ConfirmDefinition {
        self.check_attributes(element, &["title", "body", "ok", "cancel"], path);
        for child in self.children(element, path) {
            self.error(
                format!("{path}.{}", child.tag_name().name()),
                "confirm must not contain elements",
            );
        }
        let title = self
            .required_attribute(element, "title", path)
            .unwrap_or_default();
        let body = self
            .required_attribute(element, "body", path)
            .unwrap_or_default();
        let ok = self
            .required_attribute(element, "ok", path)
            .unwrap_or_default();
        let cancel = self
            .required_attribute(element, "cancel", path)
            .unwrap_or_default();
        ConfirmDefinition {
            title,
            body,
            ok,
            cancel,
        }
    }

    fn parse_layout(&mut self, element: Node<'_, '_>, path: &str) -> Layout {
        let Some(raw) = element.attribute("layout") else {
            return Layout::List;
        };
        match raw {
            "list" => Layout::List,
            "grid" => Layout::Grid,
            "pager" => Layout::Pager,
            _ => {
                self.error(
                    format!("{path}.layout"),
                    "must be `list`, `grid` or `pager`",
                );
                Layout::List
            }
        }
    }

    fn parse_tone(&mut self, element: Node<'_, '_>, path: &str) -> Tone {
        let Some(raw) = element.attribute("tone") else {
            return Tone::Normal;
        };
        match raw {
            "normal" => Tone::Normal,
            "ok" => Tone::Ok,
            "warn" => Tone::Warn,
            "danger" => Tone::Danger,
            _ => {
                self.error(format!("{path}.tone"), "must be normal, ok, warn or danger");
                Tone::Normal
            }
        }
    }

    fn parse_style(&mut self, element: Node<'_, '_>, path: &str) -> ActionStyle {
        let Some(raw) = element.attribute("style") else {
            return ActionStyle::Normal;
        };
        match raw {
            "normal" => ActionStyle::Normal,
            "primary" => ActionStyle::Primary,
            "danger" => ActionStyle::Danger,
            _ => {
                self.error(format!("{path}.style"), "must be normal, primary or danger");
                ActionStyle::Normal
            }
        }
    }

    fn int_attribute(
        &mut self,
        element: Node<'_, '_>,
        name: &str,
        path: &str,
        required: bool,
        min: i32,
        max: i32,
    ) -> Option<i32> {
        let Some(raw) = element.attribute(name) else {
            if required {
                self.error(format!("{path}.{name}"), "is required");
            }
            return None;
        };
        let value = raw.trim().parse::<i32>().ok();
        let Some(value) = value else {
            self.error(format!("{path}.{name}"), "must be an integer");
            return None;
        };
        if value < min {
            self.error(format!("{path}.{name}"), format!("must be at least {min}"));
            return None;
        }
        if value > max {
            self.error(format!("{path}.{name}"), format!("must be at most {max}"));
            return None;
        }
        Some(value)
    }

    fn check_attributes(&mut self, element: Node<'_, '_>, allowed: &[&str], path: &str) {
        for attribute in element.attributes() {
            if attribute.namespace().is_some() || !allowed.contains(&attribute.name()) {
                self.error(format!("{path}.{}", attribute.name()), "unknown attribute");
            }
        }
    }

    fn children<'a, 'input>(
        &mut self,
        element: Node<'a, 'input>,
        path: &str,
    ) -> Vec<Node<'a, 'input>> {
        let mut result = Vec::new();
        for child in element.children() {
            if child.is_element() {
                result.push(child);
            } else if child.is_text() && !child.text().is_none_or(|text| text.trim().is_empty()) {
                self.error(path, "must not contain text");
            }
        }
        result
    }

    fn required_attribute(
        &mut self,
        element: Node<'_, '_>,
        name: &str,
        path: &str,
    ) -> Option<String> {
        let value = element.attribute(name);
        let Some(value) = value else {
            self.error(format!("{path}.{name}"), "is required");
            return None;
        };
        if value.trim().is_empty() {
            self.error(format!("{path}.{name}"), "must not be empty");
            return None;
        }
        Some(value.to_owned())
    }

    fn optional_attribute(
        &mut self,
        element: Node<'_, '_>,
        name: &str,
        path: &str,
    ) -> Option<String> {
        let value = element.attribute(name)?;
        if value.trim().is_empty() {
            self.error(format!("{path}.{name}"), "must not be empty");
            return None;
        }
        Some(value.to_owned())
    }

    fn check_length(&mut self, text: &str, max: usize, path: &str, label: &str) {
        if text.chars().count() > max {
            self.error(path, format!("{label} must be at most {max} characters"));
        }
    }

    fn error(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.diagnostics.error(path, message);
    }
}
