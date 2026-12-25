//! Expected fixture documents used by tests and the editor preview.

use serde::Deserialize;
use serde_json::Value;

use crate::protocol::State;

/// One expected action result from a fixture document.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FixtureAct {
    /// Action identifier from the module.
    pub action: String,
    /// Expected protocol JSON for the action.
    pub result: Value,
}

/// Expected state, render and action results for one screen fixture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureExpectation {
    /// Module identifier expected to handle the fixture.
    pub module: String,
    /// Initial flow state for the fixture.
    pub state: State,
    /// Expected render JSON, or `null` when the screen is unmatched.
    pub render: Value,
    /// Expected action results in fixture order.
    pub acts: Vec<FixtureAct>,
}

#[derive(Deserialize)]
struct RawFixtureExpectation {
    module: String,
    state: State,
    #[serde(default)]
    render: Value,
    #[serde(default)]
    acts: Option<Vec<FixtureAct>>,
}

/// Parses an expected fixture document and checks that its state holds scalars.
///
/// # Errors
///
/// Returns a message when the document is not valid JSON, misses a required
/// field, or stores a non-scalar value in `state`.
pub fn parse_fixture_expectation(text: &str) -> Result<FixtureExpectation, String> {
    let raw: RawFixtureExpectation = serde_json::from_str(text)
        .map_err(|error| format!("invalid fixture expectation: {error}"))?;
    for value in raw.state.values() {
        match value {
            Value::String(_) | Value::Number(_) | Value::Bool(_) => {}
            Value::Null | Value::Array(_) | Value::Object(_) => {
                return Err("fixture state values must be strings, numbers or booleans".to_string());
            }
        }
    }
    Ok(FixtureExpectation {
        module: raw.module,
        state: raw.state,
        render: raw.render,
        acts: raw.acts.unwrap_or_default(),
    })
}
