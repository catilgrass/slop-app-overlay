//! Screen snapshot parsing and structural validation.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::protocol::PROTOCOL_API;

/// Immutable snapshot of one screen.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenModel {
    pub(crate) api: i32,
    #[serde(rename = "package")]
    pub(crate) package_name: String,
    pub(crate) activity: String,
    pub(crate) window_title: String,
    pub(crate) secure: bool,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) nodes: Vec<ScreenNode>,
}

impl ScreenModel {
    /// Returns the protocol version declared by the snapshot.
    #[must_use]
    pub const fn api(&self) -> i32 {
        self.api
    }

    /// Returns the package whose window produced the snapshot.
    #[must_use]
    pub fn package_name(&self) -> &str {
        &self.package_name
    }

    /// Returns the activity class name reported with the window.
    #[must_use]
    pub fn activity(&self) -> &str {
        &self.activity
    }

    /// Returns the window title reported by the accessibility service.
    #[must_use]
    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    /// Returns whether the host marked the snapshot as sensitive.
    #[must_use]
    pub const fn is_secure(&self) -> bool {
        self.secure
    }

    /// Returns the snapshot width in pixels.
    #[must_use]
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the snapshot height in pixels.
    #[must_use]
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Returns the number of nodes that can be edited.
    #[must_use]
    pub fn editable_node_count(&self) -> usize {
        self.nodes.iter().filter(|node| node.editable.0).count()
    }

    /// Returns the number of nodes that carry a hint.
    #[must_use]
    pub fn hinted_node_count(&self) -> usize {
        self.nodes.iter().filter(|node| node.hint.is_some()).count()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenNode {
    pub(crate) id: String,
    pub(crate) parent_id: Option<String>,
    pub(crate) text: Option<String>,
    pub(crate) desc: Option<String>,
    pub(crate) hint: Option<String>,
    #[serde(rename = "cls")]
    pub(crate) class_name: String,
    pub(crate) view_id: Option<String>,
    pub(crate) bounds: Vec<i32>,
    pub(crate) clickable: NodeFlag,
    pub(crate) enabled: NodeFlag,
    pub(crate) editable: NodeFlag,
    pub(crate) password: NodeFlag,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(transparent)]
pub struct NodeFlag(pub(crate) bool);

/// Parses a screen snapshot and checks its structural invariants.
///
/// # Errors
///
/// Returns a message when the text is not a valid snapshot, or when the
/// snapshot breaks the declared protocol.
pub fn parse_screen_model(text: &str) -> Result<ScreenModel, String> {
    let model: ScreenModel =
        serde_json::from_str(text).map_err(|error| format!("invalid screen snapshot: {error}"))?;
    validate(&model)?;
    Ok(model)
}

/// Reads and parses a screen snapshot from a file.
///
/// # Errors
///
/// Returns a message when the file cannot be read or does not hold a valid
/// screen snapshot.
pub fn parse_screen_file(path: &Path) -> Result<ScreenModel, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    parse_screen_model(&text)
}

fn validate(model: &ScreenModel) -> Result<(), String> {
    if model.api != PROTOCOL_API {
        return Err(format!("unsupported screen api {}", model.api));
    }
    if model.width <= 0 || model.height <= 0 {
        return Err("screen width and height must be positive".to_string());
    }
    if let Some(node) = model.nodes.iter().find(|node| node.bounds.len() != 4) {
        return Err(format!(
            "screen.nodes[{}].bounds must have four numbers",
            node.id
        ));
    }
    let index_by_id = index_nodes(&model.nodes)?;
    validate_parents(&model.nodes, &index_by_id)?;
    validate_passwords(model)
}

fn index_nodes(nodes: &[ScreenNode]) -> Result<HashMap<&str, usize>, String> {
    let mut index_by_id = HashMap::with_capacity(nodes.len());
    for (index, node) in nodes.iter().enumerate() {
        if index_by_id.insert(node.id.as_str(), index).is_some() {
            return Err(format!("nodes[{index}].id duplicates `{}`", node.id));
        }
    }
    Ok(index_by_id)
}

fn validate_parents(
    nodes: &[ScreenNode],
    index_by_id: &HashMap<&str, usize>,
) -> Result<(), String> {
    for (index, node) in nodes.iter().enumerate() {
        let Some(parent_id) = node.parent_id.as_deref() else {
            continue;
        };
        let Some(parent_index) = index_by_id.get(parent_id) else {
            return Err(format!(
                "nodes[{index}].parentId references unknown node `{parent_id}`"
            ));
        };
        if *parent_index >= index {
            return Err(format!(
                "nodes[{index}].parentId must point to an earlier node"
            ));
        }
    }
    Ok(())
}

fn validate_passwords(model: &ScreenModel) -> Result<(), String> {
    if model.nodes.iter().any(|node| node.password.0) && !model.secure {
        return Err("secure must be true when a password node is present".to_string());
    }
    for (index, node) in model.nodes.iter().enumerate() {
        if !node.password.0 {
            continue;
        }
        let has_text = node.text.as_deref().is_some_and(|text| !text.is_empty());
        let has_desc = node.desc.as_deref().is_some_and(|desc| !desc.is_empty());
        if has_text || has_desc {
            return Err(format!(
                "nodes[{index}] must clear text and desc for password nodes"
            ));
        }
    }
    Ok(())
}
