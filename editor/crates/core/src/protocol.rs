//! Protocol types shared by parsing, rendering and fixture checks.

use serde::ser::SerializeTuple as _;
use serde::{Serialize, Serializer};
use serde_json::Value;

pub const PROTOCOL_API: i32 = 1;
pub const MAX_STATE_BYTES: usize = 2048;
pub const MAX_STEPS: usize = 12;
pub const MAX_TITLE_CHARS: usize = 16;
pub const MAX_SUBTITLE_CHARS: usize = 24;
pub const MAX_ACTION_LABEL_CHARS: usize = 12;
pub const MAX_METRICS: usize = 4;
pub const MAX_LIST_ACTIONS: usize = 3;
pub const MAX_GRID_ACTIONS: usize = 6;
pub const MAX_PAGER_ACTIONS: usize = 3;
pub const MAX_WAIT_MS: i32 = 5000;
pub const DEFAULT_WAIT_FOR_MS: i32 = 3000;
pub const MAX_WAIT_FOR_MS: i32 = 10_000;
pub const MAX_SELECTOR_DEPTH: usize = 6;
pub const MAX_MODULE_CODE_POINTS: usize = 262_144;
pub const SUPPORTED_ICONS: [&str; 9] = [
    "phone", "chat", "bolt", "home", "back", "close", "family", "confirm", "help",
];

/// Flat in-memory flow state, holding only JSON strings, numbers and booleans.
pub type State = serde_json::Map<String, Value>;

pub fn state_bytes(state: &State) -> usize {
    serde_json::to_vec(state).map_or(usize::MAX, |bytes| bytes.len())
}

/// Layout chosen by a module for its action list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// A vertical list of large buttons.
    List,
    /// A three-column grid of equal actions.
    Grid,
    /// A horizontal pager with one action per page.
    Pager,
}

/// Visual tone of a value card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    /// Default card tone.
    Normal,
    /// Positive or healthy value.
    Ok,
    /// Value that needs attention.
    Warn,
    /// Value that needs immediate attention.
    Danger,
}

/// Visual weight of an action button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ActionStyle {
    /// Default action style.
    Normal,
    /// Main action style.
    Primary,
    /// Action that needs a confirmation.
    Danger,
}

/// Result of rendering one screen for the host or the editor preview.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RenderResult {
    /// Identifier of the matched screen.
    pub matched: String,
    /// Resolved view, or `None` when the matched screen declares no view.
    pub view: Option<RenderView>,
}

/// Resolved view output for one screen.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RenderView {
    /// Title displayed at the top of the overlay.
    pub title: String,
    /// Optional subtitle after value extraction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    /// Action list layout.
    pub layout: Layout,
    /// Resolved metric cards.
    pub metrics: Vec<RenderMetric>,
    /// Resolved action buttons.
    pub actions: Vec<RenderAction>,
}

/// Resolved value card.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RenderMetric {
    /// Metric identifier from the module.
    pub id: String,
    /// Human-readable label.
    pub label: String,
    /// Formatted value without the unit.
    pub value: String,
    /// Unit displayed after the value.
    pub unit: String,
    /// Number of decimal places for a numeric value.
    pub precision: u8,
    /// Visual tone.
    pub tone: Tone,
    /// Optional progress pair.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<RenderProgress>,
}

/// Resolved progress pair for a value card.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RenderProgress {
    /// Current amount.
    pub current: f64,
    /// Maximum amount.
    pub total: f64,
}

/// Resolved action button.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderAction {
    /// Action identifier from the module.
    pub id: String,
    /// Text shown on the button.
    pub label: String,
    /// Host icon name.
    pub icon: String,
    /// Visual weight.
    pub style: ActionStyle,
    /// Optional action hue in degrees from 0 to 359.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hue: Option<u16>,
}

/// Parsed module definition.
#[derive(Debug, Clone)]
pub struct ModuleDefinition {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) api: i32,
    pub(crate) packages: Vec<String>,
    pub(crate) author: String,
    pub(crate) license: String,
    pub(crate) description: String,
    pub(crate) home: String,
    pub(crate) screens: Vec<ScreenDefinition>,
    pub(crate) audit_selectors: Vec<AuditSelector>,
}

#[derive(Debug, Clone)]
pub struct AuditSelector {
    pub(crate) path: String,
    pub(crate) selector: Selector,
}

#[derive(Debug, Clone)]
pub struct ScreenDefinition {
    pub(crate) id: String,
    pub(crate) ui: Option<String>,
    pub(crate) matcher: ScreenMatch,
    pub(crate) when_state: State,
    pub(crate) view: Option<ViewDefinition>,
}

#[derive(Debug, Clone, Default)]
pub struct ScreenMatch {
    pub(crate) text: Option<String>,
    pub(crate) text_contains: Option<String>,
    pub(crate) desc: Option<String>,
    pub(crate) desc_contains: Option<String>,
    pub(crate) view_id: Option<String>,
    pub(crate) class_name: Option<String>,
    pub(crate) clickable: Option<bool>,
    pub(crate) not_text_contains: Option<String>,
    pub(crate) all_text_contains: Option<Vec<String>>,
    pub(crate) any_text_contains: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Selector {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) text_contains: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) not_text_contains: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) desc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) desc_contains: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) view_id: Option<String>,
    #[serde(rename = "cls", skip_serializing_if = "Option::is_none")]
    pub(crate) class_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) clickable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) parent: Option<Box<Self>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) within: Option<Box<Self>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) card_with: Option<Box<Self>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) index: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct ViewDefinition {
    pub(crate) title: String,
    pub(crate) subtitle: Option<ValueSource>,
    pub(crate) metrics: Vec<MetricDefinition>,
    pub(crate) actions: Vec<ActionDefinition>,
    pub(crate) layout: Layout,
}

#[derive(Debug, Clone)]
pub struct MetricDefinition {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) value: ValueSource,
    pub(crate) unit: String,
    pub(crate) precision: u8,
    pub(crate) tone: Tone,
    pub(crate) progress: Option<ProgressDefinition>,
}

#[derive(Debug, Clone)]
pub struct ProgressDefinition {
    pub(crate) current: ValueSource,
    pub(crate) total: ValueSource,
}

#[derive(Debug, Clone)]
pub enum LiteralValue {
    Text(String),
    Number(f64),
}

#[derive(Debug, Clone)]
pub enum ValueSource {
    Literal(LiteralValue),
    Extract {
        selector: Selector,
        parse: ParseMode,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseMode {
    Number,
    Text,
}

#[derive(Debug, Clone)]
pub struct ActionDefinition {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) icon: String,
    pub(crate) style: ActionStyle,
    pub(crate) hue: Option<u16>,
    pub(crate) confirm: Option<ConfirmDefinition>,
    pub(crate) steps: Vec<Step>,
    pub(crate) state: State,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConfirmDefinition {
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) ok: String,
    pub(crate) cancel: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Step {
    Click {
        select: Selector,
    },
    Tap {
        #[serde(skip_serializing_if = "Option::is_none")]
        select: Option<Selector>,
        #[serde(skip_serializing_if = "Option::is_none")]
        point: Option<TapPoint>,
    },
    Back,
    Wait {
        ms: i32,
    },
    WaitFor {
        select: Selector,
        timeout: i32,
    },
    Scroll {
        select: Selector,
        direction: ScrollDirection,
    },
    Call {
        number: String,
    },
    OpenUri {
        uri: String,
    },
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ScrollDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy)]
pub struct TapPoint {
    pub(crate) x: i32,
    pub(crate) y: i32,
}

impl Serialize for TapPoint {
    fn serialize<SerializerType>(
        &self,
        serializer: SerializerType,
    ) -> Result<SerializerType::Ok, SerializerType::Error>
    where
        SerializerType: Serializer,
    {
        let mut tuple = serializer.serialize_tuple(2)?;
        tuple.serialize_element(&self.x)?;
        tuple.serialize_element(&self.y)?;
        tuple.end()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ActResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) confirm: Option<ConfirmDefinition>,
    pub(crate) steps: Vec<Step>,
    pub(crate) state: State,
}
