//! Module matching, rendering and action planning.

use serde_json::Value;

use crate::parse_module::ModuleSummary;
use crate::parse_screen::ScreenModel;
use crate::protocol::{
    ActResult, LiteralValue, MAX_STATE_BYTES, MetricDefinition, ModuleDefinition, ParseMode,
    RenderAction, RenderMetric, RenderProgress, RenderResult, RenderView, ScreenDefinition, State,
    ValueSource, state_bytes,
};
use crate::selector::NodeIndex;

/// Renders and plans actions for one parsed module.
pub struct ModuleRunner {
    module: ModuleDefinition,
}

impl ModuleRunner {
    /// Creates a runner for a parsed module.
    #[must_use]
    pub const fn new(module: ModuleDefinition) -> Self {
        Self { module }
    }

    /// Returns the module summary.
    #[must_use]
    pub fn summary(&self) -> ModuleSummary {
        self.module.summary()
    }

    /// Returns the interface screen used by a module screen.
    #[must_use]
    pub fn ui_screen_for(&self, screen_id: &str) -> Option<&str> {
        self.module
            .screens
            .iter()
            .find(|screen| screen.id == screen_id)?
            .ui
            .as_deref()
    }

    /// Renders the current screen, or returns `None` when no screen matches.
    #[must_use]
    pub fn render(&self, screen: &ScreenModel, state: &State) -> Option<RenderResult> {
        let definition = self.match_screen(screen, state)?;
        let Some(view) = &definition.view else {
            return Some(RenderResult {
                matched: definition.id.clone(),
                view: None,
            });
        };
        let index = NodeIndex::new(screen);
        let metrics = view
            .metrics
            .iter()
            .filter_map(|metric| render_metric(metric, &index))
            .collect();
        let subtitle = view
            .subtitle
            .as_ref()
            .and_then(|source| resolve_subtitle(source, &index));
        let actions = view
            .actions
            .iter()
            .map(|action| RenderAction {
                id: action.id.clone(),
                label: action.label.clone(),
                icon: action.icon.clone(),
                style: action.style,
                hue: action.hue,
            })
            .collect();
        Some(RenderResult {
            matched: definition.id.clone(),
            view: Some(RenderView {
                title: view.title.clone(),
                subtitle,
                layout: view.layout,
                metrics,
                actions,
            }),
        })
    }

    /// Returns the confirmation and step plan for one action as protocol JSON.
    ///
    /// # Errors
    ///
    /// Returns a message when merging the action state exceeds the protocol
    /// limit or the result cannot be encoded.
    pub fn act_json(
        &self,
        screen: &ScreenModel,
        action_id: &str,
        state: &State,
    ) -> Result<Option<Value>, String> {
        let Some(definition) = self.match_screen(screen, state) else {
            return Ok(None);
        };
        let Some(action) = definition
            .view
            .as_ref()
            .and_then(|view| view.actions.iter().find(|action| action.id == action_id))
        else {
            return Ok(None);
        };
        let mut next_state = state.clone();
        for (key, value) in &action.state {
            next_state.insert(key.clone(), value.clone());
        }
        if state_bytes(&next_state) > MAX_STATE_BYTES {
            return Err(format!("state is larger than {MAX_STATE_BYTES} bytes"));
        }
        let result = ActResult {
            confirm: action.confirm.clone(),
            steps: action.steps.clone(),
            state: next_state,
        };
        serde_json::to_value(result)
            .map(Some)
            .map_err(|error| format!("cannot encode action result: {error}"))
    }

    fn match_screen<'runner>(
        &'runner self,
        screen: &ScreenModel,
        state: &State,
    ) -> Option<&'runner ScreenDefinition> {
        if screen.secure || screen.nodes.iter().any(|node| node.password.0) {
            return None;
        }
        self.module.screens.iter().find(|definition| {
            definition.when_state.iter().all(|(key, expected)| {
                state
                    .get(key)
                    .is_some_and(|actual| state_values_equal(actual, expected))
            }) && definition.matcher.matches(screen)
        })
    }
}

enum ResolvedValue {
    Text(String),
    Number(f64),
}

fn render_metric(metric: &MetricDefinition, index: &NodeIndex<'_>) -> Option<RenderMetric> {
    let resolved = resolve_value(&metric.value, index)?;
    let value = match resolved {
        ResolvedValue::Text(text) => text,
        ResolvedValue::Number(number) => format_number(number, metric.precision),
    };
    let progress = metric.progress.as_ref().and_then(|progress| {
        let current = resolve_number(&progress.current, index)?;
        let total = resolve_number(&progress.total, index)?;
        (total > 0.0).then_some(RenderProgress { current, total })
    });
    Some(RenderMetric {
        id: metric.id.clone(),
        label: metric.label.clone(),
        value,
        unit: metric.unit.clone(),
        precision: metric.precision,
        tone: metric.tone,
        progress,
    })
}

fn resolve_number(source: &ValueSource, index: &NodeIndex<'_>) -> Option<f64> {
    match resolve_value(source, index)? {
        ResolvedValue::Text(_) => None,
        ResolvedValue::Number(value) => Some(value),
    }
}

fn resolve_subtitle(source: &ValueSource, index: &NodeIndex<'_>) -> Option<String> {
    match resolve_value(source, index)? {
        ResolvedValue::Text(text) => Some(text),
        ResolvedValue::Number(number) => Some(format_default_number(number)),
    }
}

fn resolve_value(source: &ValueSource, index: &NodeIndex<'_>) -> Option<ResolvedValue> {
    match source {
        ValueSource::Literal(LiteralValue::Text(text)) => {
            (!text.trim().is_empty()).then(|| ResolvedValue::Text(text.clone()))
        }
        ValueSource::Literal(LiteralValue::Number(number)) => {
            number.is_finite().then_some(ResolvedValue::Number(*number))
        }
        ValueSource::Extract { selector, parse } => {
            let text = selector.find_in(index)?.text.as_deref()?;
            match parse {
                ParseMode::Text => {
                    let trimmed = text.trim();
                    (!trimmed.is_empty()).then(|| ResolvedValue::Text(trimmed.to_owned()))
                }
                ParseMode::Number => parse_first_number(text)
                    .filter(|value| value.is_finite())
                    .map(ResolvedValue::Number),
            }
        }
    }
}

fn state_values_equal(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Number(actual), Value::Number(expected)) => actual.as_f64() == expected.as_f64(),
        _ => actual == expected,
    }
}

fn format_number(value: f64, precision: u8) -> String {
    let digits = usize::from(precision);
    format!("{value:.digits$}")
}

fn format_default_number(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        value.to_string()
    }
}

fn parse_first_number(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    for start in 0..bytes.len() {
        if bytes[start] != b'-' && !bytes[start].is_ascii_digit() {
            continue;
        }
        let mut cursor = start;
        if bytes[cursor] == b'-' {
            cursor += 1;
        }
        let digits_start = cursor;
        while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
            cursor += 1;
        }
        if cursor == digits_start {
            continue;
        }
        if cursor + 1 < bytes.len() && bytes[cursor] == b'.' && bytes[cursor + 1].is_ascii_digit() {
            cursor += 1;
            while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
                cursor += 1;
            }
        }
        let Some(token) = text.get(start..cursor) else {
            continue;
        };
        if let Ok(value) = token.parse::<f64>()
            && value.is_finite()
        {
            return Some(value);
        }
    }
    None
}
